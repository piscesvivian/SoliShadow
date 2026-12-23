# 「彡」的第三轮：真的有笔锋。
#
# 前一轮只是"粗细不同的圆头长条"，说到底是几何，不是笔。这一轮把每一撇画成
# 有起有收的笔画：
#   - 走一条轻微上拱的曲线
#   - 笔画宽度从起笔的 60 收到收笔的 12（沿曲线逐段变宽，端点圆）
#   - 三撇之间角度、长度、起笔位置各有几度/几像素的差
# 这样在 512 上看是一笔写下来的三撇，在 32px 上仍然只剩三条清楚的白杠。
#
#   0  素撇   —— 三撇，无重影
#   1  双曝   —— 最上一撇是"影"（白色 45%），向右上错开一点
#   2  错落   —— 角度差更大、起笔更参差，最像手写
#
# 用法：pwsh tools\icon-san-brush.ps1
param([string]$OutDir = "design\icon\san-brush")

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
Add-Type -AssemblyName System.Drawing

$white = [System.Drawing.Color]::White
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

function Fill-Base($g, [single]$c, [single]$k) {
    $ca = Convert-Hex '#FF8A5B'
    $cb = Convert-Hex '#B8331F'
    $mask = New-RoundRect 0 0 $c $c (116 * $k)
    $region = [System.Drawing.Region]::new($mask)
    $g.SetClip($region, [System.Drawing.Drawing2D.CombineMode]::Replace)
    $brush = [System.Drawing.Drawing2D.LinearGradientBrush]::new(
        [System.Drawing.PointF]::new(0, 0),
        [System.Drawing.PointF]::new($c, $c),
        $ca, $cb
    )
    $brush.GammaCorrection = $true
    $g.FillRectangle($brush, 0, 0, $c, $c)
    $brush.Dispose()
    $g.ResetClip()
    $region.Dispose(); $mask.Dispose()
}

# 二次贝塞尔取点：P0 收笔端（细），P2 起笔端（粗），控制点在中点上方 bow
function Get-BezierPoint([single]$t, $s) {
    $mt = 1.0 - $t
    $x = $mt * $mt * $s.X1 + 2 * $mt * $t * $s.CX + $t * $t * $s.X2
    $y = $mt * $mt * $s.Y1 + 2 * $mt * $t * $s.CY + $t * $t * $s.Y2
    return @($x, $y)
}

# 一撇：沿曲线分段画，宽度从 wEnd 线性过渡到 wStart（t=0 是收笔端）
function Draw-Sweep($g, [single]$k, $s) {
    $steps = 48
    $col = if ($s.Alpha) { [System.Drawing.Color]::FromArgb($s.Alpha, 255, 255, 255) } else { $white }
    $prev = Get-BezierPoint 0 $s
    for ($i = 1; $i -le $steps; $i++) {
        $t = $i / [single]$steps
        $cur = Get-BezierPoint $t $s
        $w = $s.WEnd + ($s.WStart - $s.WEnd) * [Math]::Pow($t, 0.7)   # 收得快一点，像真收锋
        $pen = [System.Drawing.Pen]::new($col, ($w * $k))
        $pen.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
        $pen.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
        $g.DrawLine($pen, ($prev[0] * $k), ($prev[1] * $k), ($cur[0] * $k), ($cur[1] * $k))
        $pen.Dispose()
        $prev = $cur
    }
}

# 一撇的几何：给定中心、长、角度、拱高、起笔粗细
function New-Sweep($cx, $cy, $len, $deg, $bow, $wStart, $wEnd, $alpha) {
    $rad = $deg * [Math]::PI / 180.0
    $ux = [Math]::Cos($rad); $uy = -[Math]::Sin($rad)
    $half = $len / 2.0
    # 起笔在右上（粗），收笔在左下（细）
    $x2 = $cx + $ux * $half; $y2 = $cy + $uy * $half
    $x1 = $cx - $ux * $half; $y1 = $cy - $uy * $half
    return @{
        X1 = $x1; Y1 = $y1
        X2 = $x2; Y2 = $y2
        CX = ($x1 + $x2) / 2.0
        CY = (($y1 + $y2) / 2.0) - $bow
        WStart = $wStart; WEnd = $wEnd; Alpha = $alpha
    }
}

function Render([int]$size, $sweeps) {
    $c = $size * $ss
    $k = $c / 512.0
    $bmp = [System.Drawing.Bitmap]::new($c, $c, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.Clear([System.Drawing.Color]::Transparent)

    Fill-Base $g $c $k
    foreach ($s in $sweeps) { Draw-Sweep $g $k $s }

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

$variants = [ordered]@{
    # 收笔不收到针尖：细端留 22 左右，32px 下才不至于整条淡掉
    '0-plain'  = @(
        (New-Sweep 256 150 250 10 7 74 30 0),
        (New-Sweep 256 260 216 10 7 70 28 0),
        (New-Sweep 256 366 182 10 6 66 26 0)
    )
    '1-ghost'  = @(
        (New-Sweep 270 140 240 10 7 58 22 112),
        (New-Sweep 252 254 240 10 7 60 23 0),
        (New-Sweep 252 360 204 10 6 56 21 0)
    )
    '2-hand'   = @(
        (New-Sweep 250 148 250 13 10 64 24 0),
        (New-Sweep 262 256 206 7  6  58 22 0),
        (New-Sweep 244 360 172 11 8  60 20 0)
    )
}

$out = Join-Path $root $OutDir
$null = New-Item -ItemType Directory -Force -Path $out

foreach ($key in $variants.Keys) {
    $sweeps = $variants[$key]
    foreach ($size in 512, 32) {
        $img = Render $size $sweeps
        $name = if ($size -eq 512) { "$key.png" } else { "$key-32.png" }
        $img.Save((Join-Path $out $name), [System.Drawing.Imaging.ImageFormat]::Png)
        $img.Dispose()
    }
    Write-Host ("  {0}" -f $key)
}
