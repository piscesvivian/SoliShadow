# 三撇各自上色：不是换一块彩色底，是让三笔本身有颜色。
#
# 三色的来路：朱砂 / 藤黄 / 花青 —— 中国画的三原色料，正好对应"三撇"是三笔写下来的。
# 顺着从暖到冷走：第一撇朱砂、第二撇藤黄、第三撇花青。
#
# 四版：
#   ink    墨底 + 三色实笔        —— 颜色最跳，最"彩色"
#   paper  纸白底 + 三色实笔      —— 像画册、版画，艺术气最重
#   sheen  墨底 + 每笔自带明暗     —— 同色系从亮到深，笔不"平"
#   white  纯白底 + 三色实笔      —— 最干净，适合做成浅色任务栏
#
# 用法：pwsh tools\icon-san-tricolor.ps1 [-Angle 12] [-Lens 220,234,248] [-Only paper]
param(
    [string]$OutDir = "design\icon\san-tricolor",
    [double]$Angle = 12,
    [int[]]$Lens = @(220, 234, 248),
    [int[]]$Widths = @(64, 68, 72),
    [string]$Only = ""
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
Add-Type -AssemblyName System.Drawing

$ss = 4

function Convert-Hex([string]$hex) {
    $h = $hex.TrimStart('#')
    return [System.Drawing.Color]::FromArgb(
        255,
        [Convert]::ToInt32($h.Substring(0, 2), 16),
        [Convert]::ToInt32($h.Substring(2, 2), 16),
        [Convert]::ToInt32($h.Substring(4, 2), 16)
    )
}

function New-RoundRect([single]$x, [single]$y, [single]$w, [single]$h, [single]$r) {
    $p = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $d = [Math]::Min($r * 2, [Math]::Min($w, $h))
    $p.AddArc($x, $y, $d, $d, 180, 90)
    $p.AddArc($x + $w - $d, $y, $d, $d, 270, 90)
    $p.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90)
    $p.AddArc($x, $y + $h - $d, $d, $d, 90, 90)
    $p.CloseFigure()
    return $p
}

function Get-BezierPoint([single]$t, $s) {
    $mt = 1.0 - $t
    $x = $mt * $mt * $s.X1 + 2 * $mt * $t * $s.CX + $t * $t * $s.X2
    $y = $mt * $mt * $s.Y1 + 2 * $mt * $t * $s.CY + $t * $t * $s.Y2
    return @($x, $y)
}

function New-Sweep($cx, $cy, $len, $deg, $bow, $wStart, $wEnd, [string]$hex) {
    $rad = $deg * [Math]::PI / 180.0
    $ux = [Math]::Cos($rad); $uy = -[Math]::Sin($rad)
    $half = $len / 2.0
    $x2 = $cx + $ux * $half; $y2 = $cy + $uy * $half   # 起笔（粗）
    $x1 = $cx - $ux * $half; $y1 = $cy - $uy * $half   # 收笔（细）
    return @{
        X1 = $x1; Y1 = $y1; X2 = $x2; Y2 = $y2
        CX = ($x1 + $x2) / 2.0; CY = (($y1 + $y2) / 2.0) - $bow
        WStart = $wStart; WEnd = $wEnd
        Color = (Convert-Hex $hex)
    }
}

# 画一撇。$sheen=$true 时笔内自带同色系明暗（起笔亮、收笔深），画出来有厚度。
function Draw-Sweep($g, [single]$k, $s, [bool]$sheen) {
    $steps = 56
    $base = $s.Color
    $light = [System.Drawing.Color]::FromArgb(
        255,
        [Math]::Min(255, [int]($base.R + ($base.R * 0.35) + 26)),
        [Math]::Min(255, [int]($base.G + ($base.G * 0.35) + 26)),
        [Math]::Min(255, [int]($base.B + ($base.B * 0.35) + 26))
    )
    $deep = [System.Drawing.Color]::FromArgb(
        255,
        [int]($base.R * 0.72),
        [int]($base.G * 0.72),
        [int]($base.B * 0.72)
    )

    $brush = $null
    if ($sheen) {
        $p1 = Get-BezierPoint 1 $s
        $p0 = Get-BezierPoint 0 $s
        $x0 = [single]([Math]::Min($p1[0], $p0[0]) * $k) - 60
        $y0 = [single]([Math]::Min($p1[1], $p0[1]) * $k) - 60
        $w = [single]([Math]::Abs($p1[0] - $p0[0]) * $k + 120)
        $h = [single]([Math]::Abs($p1[1] - $p0[1]) * $k + 120)
        if ($w -lt 8) { $w = 8 }
        if ($h -lt 8) { $h = 8 }
        $brush = [System.Drawing.Drawing2D.LinearGradientBrush]::new(
            [System.Drawing.RectangleF]::new($x0, $y0, $w, $h), $light, $deep, 30.0
        )
        $brush.GammaCorrection = $true
    }

    $prev = Get-BezierPoint 0 $s
    for ($i = 1; $i -le $steps; $i++) {
        $t = $i / [single]$steps
        $cur = Get-BezierPoint $t $s
        $wdt = $s.WEnd + ($s.WStart - $s.WEnd) * [Math]::Pow($t, 0.7)
        $fill = if ($sheen) { $brush } else { [System.Drawing.SolidBrush]::new($base) }
        $pen = [System.Drawing.Pen]::new($fill, ($wdt * $k))
        $pen.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
        $pen.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
        $g.DrawLine($pen, ($prev[0] * $k), ($prev[1] * $k), ($cur[0] * $k), ($cur[1] * $k))
        $pen.Dispose()
        if (-not $sheen) { $fill.Dispose() }
        $prev = $cur
    }
    if ($brush) { $brush.Dispose() }
}

function Render([int]$size, [string]$bgHex, [bool]$tile, $sweeps, [bool]$sheen) {
    $c = $size * $ss
    $k = $c / 512.0
    $bmp = [System.Drawing.Bitmap]::new($c, $c, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.Clear([System.Drawing.Color]::Transparent)

    $bg = Convert-Hex $bgHex
    $bb = [System.Drawing.SolidBrush]::new($bg)
    if ($tile) {
        $p = New-RoundRect 0 0 $c $c (116 * $k)
        $g.FillPath($bb, $p); $p.Dispose()
    } else {
        $g.FillRectangle($bb, 0, 0, $c, $c)
    }
    $bb.Dispose()

    foreach ($s in $sweeps) { Draw-Sweep $g $k $s $sheen }

    $g.Dispose()
    $out = [System.Drawing.Bitmap]::new($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $og = [System.Drawing.Graphics]::FromImage($out)
    $og.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $og.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $og.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
    $og.Clear([System.Drawing.Color]::Transparent)
    $og.DrawImage($bmp, [System.Drawing.Rectangle]::new(0, 0, $size, $size))
    $og.Dispose(); $bmp.Dispose()
    return $out
}

# 三笔：朱砂 / 藤黄 / 花青，由短到长（最短在上）
# 角度、长度、粗细都可以从命令行调，方便一版一版比
$tipW = { param($w) [int]($w * 0.42) }   # 收笔细端 ≈ 起笔的 42%，不至于变针尖，也不至于像钝头

$sweeps = @(
    (New-Sweep 256 148 $Lens[0] $Angle 6 $Widths[0] (& $tipW $Widths[0]) '#D9563C'),
    (New-Sweep 256 262 $Lens[1] $Angle 6 $Widths[1] (& $tipW $Widths[1]) '#EFAE3C'),
    (New-Sweep 256 372 $Lens[2] $Angle 6 $Widths[2] (& $tipW $Widths[2]) '#2F7E9E')
)

$jobs = @(
    @{ Key = 'ink';   Bg = '#17191E'; Tile = $true;  Sheen = $false; Note = '墨底 三色实笔' },
    @{ Key = 'paper'; Bg = '#F6F1E7'; Tile = $true;  Sheen = $false; Note = '纸白底 三色实笔' },
    @{ Key = 'sheen'; Bg = '#17191E'; Tile = $true;  Sheen = $true;  Note = '墨底 每笔自带明暗' },
    @{ Key = 'white'; Bg = '#FFFFFF'; Tile = $true;  Sheen = $false; Note = '纯白底 三色实笔' }
)

if ($Only) { $jobs = $jobs | Where-Object { $_.Key -eq $Only } }

$out = Join-Path $root $OutDir
$null = New-Item -ItemType Directory -Force -Path $out

foreach ($j in $jobs) {
    foreach ($size in 512, 32) {
        $img = Render $size $j.Bg $j.Tile $sweeps $j.Sheen
        $name = if ($size -eq 512) { "$($j.Key).png" } else { "$($j.Key)-32.png" }
        $img.Save((Join-Path $out $name), [System.Drawing.Imaging.ImageFormat]::Png)
        $img.Dispose()
    }
    Write-Host ("  {0}" -f $j.Note)
}
