# 「彡」的下一轮：斜度已经压住了，但三条一模一样的长条像印刷品，缺笔意。
#
# 四个做法，都在"稳"的前提下加手感：
#   A 笔锋   —— 三笔由粗到细（56/46/36），长度递减，像毛笔一路收锋写下的三撇
#   B 微弧   —— 三条都带一点上拱的弧度，粗细一致，像甩出来的笔画而不是尺子画的
#   C 手写   —— 每笔角度差 2~4°、起笔错开几个像素，读起来是"手写的三撇"但仍然齐整
#   D 双曝   —— 上面两笔实、最上一笔半透明向右上错开，就是"影"——三层里只剩一层，
#               正好是去重的意思（这一版最贴品牌）
#
# 底：珊瑚→朱砂 45° 渐变；标：白色；所有版本斜度不超过 13°。
#
# 用法：pwsh tools\icon-san-art.ps1
param([string]$OutDir = "design\icon\san-art")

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

# 一笔：中心 (cx,cy)、长 L、角度 deg（右端略高）、粗 t、上拱 bow；
# bow > 0 时走二次贝塞尔，笔画中间往上顶 bow 像素。
function Get-Stroke($cx, $cy, $len, $deg, $bow, [single]$k) {
    $rad = $deg * [Math]::PI / 180.0
    $ux = [Math]::Cos($rad); $uy = -[Math]::Sin($rad)
    $half = $len / 2.0
    $x1 = $cx - $ux * $half; $y1 = $cy - $uy * $half
    $x2 = $cx + $ux * $half; $y2 = $cy + $uy * $half

    $path = [System.Drawing.Drawing2D.GraphicsPath]::new()
    if ([Math]::Abs($bow) -lt 0.5) {
        $path.AddLine($x1 * $k, $y1 * $k, $x2 * $k, $y2 * $k)
    } else {
        $mx = ($x1 + $x2) / 2.0
        $my = ($y1 + $y2) / 2.0 - $bow
        $path.AddBezier(
            ($x1 * $k), ($y1 * $k),
            (($x1 * 0.75 + $mx * 0.25) * $k), (($y1 * 0.75 + $my * 0.25) * $k),
            (($x2 * 0.75 + $mx * 0.25) * $k), (($y2 * 0.75 + $my * 0.25) * $k),
            ($x2 * $k), ($y2 * $k)
        )
    }
    return $path
}

# 一组笔画的共同包围盒居中
function Draw-Strokes($g, [single]$k, $strokes) {
    $minX = [single]::MaxValue; $maxX = [single]::MinValue
    $minY = [single]::MaxValue; $maxY = [single]::MinValue
    foreach ($s in $strokes) {
        $p = Get-Stroke $s.CX $s.CY $s.Len $s.Deg $s.Bow $k
        $b = $p.GetBounds()
        $p.Dispose()
        $padX = $s.Thick / 2.0 * $k
        $minX = [Math]::Min($minX, $b.Left - $padX); $maxX = [Math]::Max($maxX, $b.Right + $padX)
        $minY = [Math]::Min($minY, $b.Top - $padX);  $maxY = [Math]::Max($maxY, $b.Bottom + $padX)
    }
    $dx = (256.0 * $k) - (($minX + $maxX) / 2.0)
    $dy = (256.0 * $k) - (($minY + $maxY) / 2.0)

    foreach ($s in $strokes) {
        $p = Get-Stroke ($s.CX + $dx / $k) ($s.CY + $dy / $k) $s.Len $s.Deg $s.Bow $k
        $col = if ($s.Alpha) { [System.Drawing.Color]::FromArgb($s.Alpha, 255, 255, 255) } else { $white }
        $pen = [System.Drawing.Pen]::new($col, ($s.Thick * $k))
        $pen.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
        $pen.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
        $g.DrawPath($pen, $p)
        $pen.Dispose(); $p.Dispose()
    }
}

function Render([int]$size, $strokes) {
    $c = $size * $ss
    $k = $c / 512.0
    $bmp = [System.Drawing.Bitmap]::new($c, $c, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.Clear([System.Drawing.Color]::Transparent)

    Fill-Base $g $c $k
    Draw-Strokes $g $k $strokes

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
    # A 笔锋：由粗到细，收锋的感觉
    'a-brush' = @(
        @{ CX = 256; CY = 156; Len = 246; Deg = 9;  Bow = 0; Thick = 58; Alpha = 0 },
        @{ CX = 256; CY = 258; Len = 214; Deg = 9;  Bow = 0; Thick = 46; Alpha = 0 },
        @{ CX = 256; CY = 356; Len = 178; Deg = 9;  Bow = 0; Thick = 36; Alpha = 0 }
    )
    # B 微弧：三条一样的粗，但都拱起来，像甩出来的
    'b-arc' = @(
        @{ CX = 256; CY = 156; Len = 240; Deg = 8;  Bow = 12; Thick = 52; Alpha = 0 },
        @{ CX = 256; CY = 258; Len = 240; Deg = 8;  Bow = 12; Thick = 52; Alpha = 0 },
        @{ CX = 256; CY = 360; Len = 240; Deg = 8;  Bow = 12; Thick = 52; Alpha = 0 }
    )
    # C 手写：每笔角度、长度、起笔位置都不一样，但有秩序
    'c-hand' = @(
        @{ CX = 250; CY = 152; Len = 240; Deg = 13; Bow = 6;  Thick = 54; Alpha = 0 },
        @{ CX = 258; CY = 256; Len = 206; Deg = 8;  Bow = 5;  Thick = 52; Alpha = 0 },
        @{ CX = 244; CY = 358; Len = 172; Deg = 11; Bow = 7;  Thick = 50; Alpha = 0 }
    )
    # D 双曝：最上一笔是"影"，半透明错开
    'd-ghost' = @(
        @{ CX = 268; CY = 140; Len = 236; Deg = 9;  Bow = 0;  Thick = 52; Alpha = 110 },
        @{ CX = 254; CY = 254; Len = 236; Deg = 9;  Bow = 0;  Thick = 54; Alpha = 0 },
        @{ CX = 254; CY = 358; Len = 200; Deg = 9;  Bow = 0;  Thick = 54; Alpha = 0 }
    )
}

$out = Join-Path $root $OutDir
$null = New-Item -ItemType Directory -Force -Path $out

foreach ($key in $variants.Keys) {
    $strokes = $variants[$key]
    foreach ($size in 512, 32) {
        $img = Render $size $strokes
        $name = if ($size -eq 512) { "$key.png" } else { "$key-32.png" }
        $img.Save((Join-Path $out $name), [System.Drawing.Imaging.ImageFormat]::Png)
        $img.Dispose()
    }
    Write-Host ("  {0}" -f $key)
}
