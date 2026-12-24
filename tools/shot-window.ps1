# 抓 GPUI 窗口快照，尽量不打扰人：
#   1) 优先把窗口挪到屏幕外（-4000,-4000）再抓，抓完关掉，全程不出现在用户眼前；
#   2) 抓法按可靠度降级：PrintWindow(PW_RENDERFULLCONTENT) → BitBlt(窗口 DC) → 全屏 CopyFromScreen。
# 用法：
#   .\shot-window.ps1 -Exe .\target\debug\solishadow-app.exe -Out shot.png -WaitMs 2500
#   .\shot-window.ps1 -Out shot.png -TargetPid 1234        # 抓已在跑的进程
param(
    [string]$Exe,
    [string]$Out = "$env:TEMP\solishadow-shot.png",
    [int]$WaitMs = 2500,
    [int]$TargetPid,
    [switch]$KeepOffscreen,   # 挪出屏幕后不挪回来（用于无人值守批量抓图）
    [switch]$OnScreen         # 不挪窗口，直接在原位抓（对照用）
)

Add-Type -AssemblyName System.Drawing

# 抓图进程自己必须是 DPI 感知的：200% 缩放下，非感知进程拿到的窗口矩形是"虚拟像素"，
# PrintWindow 只把左上角一半内容画进 DC，截出来就像布局被裁掉半屏。
Add-Type -Namespace Win32Dpi -Name Api -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();'
[void][Win32Dpi.Api]::SetProcessDPIAware()

Add-Type @'
using System;
using System.Runtime.InteropServices;
public class Win32Shot {
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint flags);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
    [DllImport("user32.dll")] public static extern IntPtr GetWindowDC(IntPtr h);
    [DllImport("user32.dll")] public static extern int ReleaseDC(IntPtr h, IntPtr dc);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("gdi32.dll")] public static extern IntPtr CreateCompatibleDC(IntPtr dc);
    [DllImport("gdi32.dll")] public static extern IntPtr CreateCompatibleBitmap(IntPtr dc, int w, int h);
    [DllImport("gdi32.dll")] public static extern IntPtr SelectObject(IntPtr dc, IntPtr obj);
    [DllImport("gdi32.dll")] public static extern bool BitBlt(IntPtr dst, int x, int y, int w, int h, IntPtr src, int sx, int sy, uint rop);
    [DllImport("gdi32.dll")] public static extern bool DeleteObject(IntPtr obj);
    [DllImport("gdi32.dll")] public static extern bool DeleteDC(IntPtr dc);
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
}
'@

function Get-MainWindow([int]$procId) {
    $p = Get-Process -Id $procId -ErrorAction Stop
    for ($i = 0; $i -lt 60; $i++) {
        $p.Refresh()
        if ($p.MainWindowHandle -ne [IntPtr]::Zero) { return $p.MainWindowHandle }
        Start-Sleep -Milliseconds 200
    }
    throw "窗口句柄迟迟没出现"
}

function Save-Shot([IntPtr]$hwnd, [string]$path, [int]$mode) {
    $r = New-Object Win32Shot+RECT
    [void][Win32Shot]::GetWindowRect($hwnd, [ref]$r)
    $w = $r.Right - $r.Left
    $h = $r.Bottom - $r.Top
    if ($w -le 0 -or $h -le 0) { throw "窗口矩形无效: ${w}x${h}" }

    $screenDc = [Win32Shot]::GetWindowDC($hwnd)
    $memDc = [Win32Shot]::CreateCompatibleDC($screenDc)
    $bmp = [Win32Shot]::CreateCompatibleBitmap($screenDc, $w, $h)
    $old = [Win32Shot]::SelectObject($memDc, $bmp)
    $ok = $false
    if ($mode -eq 0) {
        $ok = [Win32Shot]::PrintWindow($hwnd, $memDc, 2)      # PW_RENDERFULLCONTENT
    } else {
        $ok = [Win32Shot]::BitBlt($memDc, 0, 0, $w, $h, $screenDc, 0, 0, 0x00CC0020)
    }
    $img = [System.Drawing.Image]::FromHbitmap($bmp)
    [void][Win32Shot]::SelectObject($memDc, $old)
    [void][Win32Shot]::DeleteObject($bmp)
    [void][Win32Shot]::DeleteDC($memDc)
    [void][Win32Shot]::ReleaseDC($hwnd, $screenDc)

    # 判黑：抽样看亮度方差，全黑说明 GPU 合成窗口没被抓到
    $b = New-Object System.Drawing.Bitmap($img)
    $sum = 0; $sum2 = 0; $n = 0
    for ($y = 0; $y -lt $b.Height; $y += 17) {
        for ($x = 0; $x -lt $b.Width; $x += 17) {
            $c = $b.GetPixel($x, $y)
            $v = ($c.R + $c.G + $c.B) / 3
            $sum += $v; $sum2 += $v * $v; $n++
        }
    }
    $mean = $sum / $n
    $var = [Math]::Max(0, ($sum2 / $n) - ($mean * $mean))
    $img.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
    $img.Dispose(); $b.Dispose()
    $modeName = @("PrintWindow", "BitBlt")[$mode]
    return [pscustomobject]@{ Path = $path; Size = "${w}x${h}"; Mean = [Math]::Round($mean, 1); StdDev = [Math]::Round([Math]::Sqrt($var), 1); Mode = $modeName }
}

$started = $null
if (-not $TargetPid) {
    if (-not $Exe) { throw "要么给 -Exe，要么给 -Pid" }
    $started = Start-Process -FilePath $Exe -PassThru
    $TargetPid = $started.Id
}
$hwnd = Get-MainWindow $TargetPid
Start-Sleep -Milliseconds $WaitMs

if (-not $OnScreen) {
    # 挪到屏幕外：DWM 仍然合成，但人眼看不到（多显示器时 -4000 也可能在屏上，所以用 -20000）
    [void][Win32Shot]::SetWindowPos($hwnd, [IntPtr]::Zero, -20000, -20000, 0, 0, 0x0001 -bor 0x0004)
    Start-Sleep -Milliseconds 600
}

$result = $null
foreach ($mode in 0, 1) {
    try {
        $r = Save-Shot $hwnd $Out $mode
        if ($r.StdDev -gt 3) { $result = $r; break }
        else { Write-Host ("{0} 抓到近乎纯色画面 (stddev={1})，降级" -f @("PrintWindow", "BitBlt")[$mode], $r.StdDev) }
    } catch {
        Write-Host ("{0} 失败: {1}" -f @("PrintWindow", "BitBlt")[$mode], $_.Exception.Message)
    }
}

if (-not $result) {
    # 最后的兜底：挪回屏内 + 全屏截，必然出图但会闪一下
    [void][Win32Shot]::SetWindowPos($hwnd, [IntPtr]::Zero, 60, 60, 0, 0, 0x0001 -bor 0x0004)
    Start-Sleep -Milliseconds 900
    Add-Type -AssemblyName System.Windows.Forms
    Add-Type -AssemblyName System.Drawing
    $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $bmp = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
    $bmp.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose(); $bmp.Dispose()
    $result = [pscustomobject]@{ Path = $Out; Size = "$($bounds.Width)x$($bounds.Height)"; Mean = -1; StdDev = -1; Mode = "CopyFromScreen(兜底)" }
}

$result | Format-List

if ($started -and -not $KeepOffscreen) {
    $started.Refresh()
    if (-not $started.HasExited) { [void]$started.CloseMainWindow(); Start-Sleep -Milliseconds 400 }
}
