# 抓 README 用的界面截图：驱动模式下逐页起一次进程，灌示例数据后抓图，再缩到 1×。
#
# 为什么要走驱动而不是抓屏：驱动模式把窗口建在屏幕外（SOLUNE_QUIET=1），
# 不影响用户桌面，也不会闪；截图是窗口 framebuffer 直出，跟 DPI 缩放无关。
#
# 用法：pwsh tools\shots.ps1            （图片落到 docs\screenshots\）
#       pwsh tools\shots.ps1 -Width 1600
param(
    [string]$Exe = "target\debug\solune-app.exe",
    [string]$OutDir = "docs\screenshots",
    [string]$Size = "1920x1080",
    [int]$Width = 1920
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
Add-Type -AssemblyName System.Drawing

if (-not (Test-Path $Exe)) { throw "找不到 $Exe，先 cargo build -p solune-app --features driver" }
$outPath = Join-Path $root $OutDir
$null = New-Item -ItemType Directory -Force -Path $outPath

# 每页一个 demo 开关 + 落点，键是输出文件名。
$pages = [ordered]@{
    'setup'    = @{ Env = 'SOLUNE_DEMO_SETUP';    Page = 'setup' }
    'results'  = @{ Env = 'SOLUNE_DEMO_RESULTS';  Page = 'results' }
    'progress' = @{ Env = 'SOLUNE_DEMO_PROGRESS'; Page = 'progress' }
    'cache'    = @{ Env = 'SOLUNE_DEMO_CACHE';    Page = 'cache' }
    'settings' = @{ Env = $null;                  Page = 'settings' }
}

# 沙箱：LOCALAPPDATA 指到临时目录，prefs / 索引 / 缩略图都不碰真机上的那一份。
$sandbox = Join-Path $env:TEMP ("solune-shots-" + $PID)
$null = New-Item -ItemType Directory -Force -Path $sandbox

foreach ($name in $pages.Keys) {
    $spec = $pages[$name]
    $raw = Join-Path $sandbox ("$name@2x.png")

    $env:LOCALAPPDATA = $sandbox
    $env:GPUI_KIT_DRIVER = 'stdin'
    $env:GPUI_KIT_DRIVER_SIZE = $Size
    $env:SOLUNE_QUIET = '1'
    $env:SOLUNE_THEME = 'light'
    $env:SOLUNE_LANG = 'zh'
    $env:SOLUNE_PAGE = $spec.Page
    foreach ($k in 'SOLUNE_DEMO_SETUP', 'SOLUNE_DEMO_RESULTS', 'SOLUNE_DEMO_PROGRESS', 'SOLUNE_DEMO_CACHE') {
        Remove-Item "Env:$k" -ErrorAction SilentlyContinue
    }
    if ($spec.Env) { Set-Item "Env:$($spec.Env)" '1' }

    $cmds = @('wait 2200', "screenshot $raw", 'quit') -join "`n"
    $null = $cmds | & (Join-Path $root $Exe) 2>&1

    if (-not (Test-Path $raw)) { throw "$name 没抓到图" }

    # 驱动截图是 scale 倍大小（本机 200% → 2×），缩回 1× 再存，README 里体积才合理。
    $src = [System.Drawing.Image]::FromFile($raw)
    $h = [int][Math]::Round($src.Height * ($Width / $src.Width))
    $dst = [System.Drawing.Bitmap]::new($Width, $h, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($dst)
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.DrawImage($src, 0, 0, $Width, $h)
    $g.Dispose(); $src.Dispose()

    $final = Join-Path $outPath "$name.png"
    $dst.Save($final, [System.Drawing.Imaging.ImageFormat]::Png)
    $dst.Dispose()
    Write-Host ("  {0,-9} {1}x{2}  {3}" -f $name, $Width, $h, $final.Substring($root.Length + 1))
}

Remove-Item Env:SOLUNE_PAGE, Env:SOLUNE_QUIET, Env:SOLUNE_THEME, Env:SOLUNE_LANG -ErrorAction SilentlyContinue
Remove-Item Env:GPUI_KIT_DRIVER, Env:GPUI_KIT_DRIVER_SIZE -ErrorAction SilentlyContinue
Remove-Item -Recurse -Force $sandbox -ErrorAction SilentlyContinue
