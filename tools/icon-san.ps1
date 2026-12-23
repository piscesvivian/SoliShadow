# 「彡」方向的稳版：三项参数各试一版，解决"太斜、看着不稳"。
#
# 原来那一版是三根 26° 斜杠，整体重心往右上倾倒，像"快进"按钮；
# 这里把斜度压下来，并给三种不同做法：
#   A  10° 微斜 · 三条等长        —— 还有一点动势，但已经站得住
#   B   0° 全平 · 长度递减        —— 最稳，读作"叠在一起的三层"，去重的意象更明确
#   C  10° 微斜 · 长度递减 · 右端对齐 —— 斜度压住了，右端的整齐给它一条"边"，稳住重心
#
# 底用珊瑚→朱砂的渐变（彩色、有层次，不是一块纯色板），字标白色。
#
# 用法：pwsh tools\icon-san.ps1
param([string]$OutDir = "design\icon\san")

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

# 三根条：算好端点 → 整体居中 → 圆弧端点描出来
function Draw-Bars($g, [single]$k, [single]$angleDeg, [single[]]$lengths, [single]$pitch,
                   [single]$thick, [string]$align) {
    $rad = $angleDeg * [Math]::PI / 180.0
    $ux = [Math]::Cos($rad)   # 越长的那头朝右上
    $uy = -[Math]::Sin($rad)

    $bars = @()
    $n = $lengths.Count
    for ($i = 0; $i -lt $n; $i++) {
        $cy = 256.0 + ($i - ($n - 1) / 2.0) * $pitch
        $half = $lengths[$i] / 2.0
        $bars += @{
            CX = 256.0
            CY = $cy
            X1 = 256.0 - $ux * $half
            Y1 = $cy - $uy * $half
            X2 = 256.0 + $ux * $half
            Y2 = $cy + $uy * $half
        }
    }

    switch ($align) {
        'right' {
            $maxX = ($bars | ForEach-Object { $_.X2 } | Measure-Object -Maximum).Maximum
            foreach ($b in $bars) {
                $d = $maxX - $b.X2
                $b.X1 += $d; $b.X2 += $d
            }
        }
        'left' {
            $minX = ($bars | ForEach-Object { $_.X1 } | Measure-Object -Minimum).Minimum
            foreach ($b in $bars) {
                $d = $minX - $b.X1
                $b.X1 += $d; $b.X2 += $d
            }
        }
    }

    # 用含端点圆头的包围盒居中，避免"重心偏"
    $half2 = $thick / 2.0
    $xs = @(); $ys = @()
    foreach ($b in $bars) {
        $xs += $b.X1 - $half2; $xs += $b.X2 + $half2
        $ys += $b.Y1 - $half2; $ys += $b.Y2 + $half2
    }
    $dx = 256.0 - ((($xs | Measure-Object -Minimum).Minimum + ($xs | Measure-Object -Maximum).Maximum) / 2.0)
    $dy = 256.0 - ((($ys | Measure-Object -Minimum).Minimum + ($ys | Measure-Object -Maximum).Maximum) / 2.0)

    $pen = [System.Drawing.Pen]::new($white, ($thick * $k))
    $pen.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
    $pen.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
    foreach ($b in $bars) {
        $g.DrawLine($pen, (($b.X1 + $dx) * $k), (($b.Y1 + $dy) * $k),
                          (($b.X2 + $dx) * $k), (($b.Y2 + $dy) * $k))
    }
    $pen.Dispose()
}

function Render([int]$size, $variant) {
    $c = $size * $ss
    $k = $c / 512.0
    $bmp = [System.Drawing.Bitmap]::new($c, $c, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.Clear([System.Drawing.Color]::Transparent)

    Fill-Base $g $c $k
    Draw-Bars $g $k $variant.Angle $variant.Lengths $variant.Pitch $variant.Thick $variant.Align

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
    'a-tilt10'  = @{ Name = 'A 10° 微斜 · 等长';          Angle = 10.0; Lengths = @(238, 238, 238); Pitch = 100; Thick = 54; Align = 'center' }
    'b-flat'    = @{ Name = 'B 全平 · 长度递减';            Angle = 0.0;  Lengths = @(238, 206, 174); Pitch = 100; Thick = 54; Align = 'left' }
    'c-tilt10r' = @{ Name = 'C 10° 微斜 · 递减 · 右对齐';   Angle = 10.0; Lengths = @(240, 208, 176); Pitch = 100; Thick = 54; Align = 'right' }
}

$out = Join-Path $root $OutDir
$null = New-Item -ItemType Directory -Force -Path $out

foreach ($key in $variants.Keys) {
    $v = $variants[$key]
    foreach ($size in 512, 32) {
        $img = Render $size $v
        $name = if ($size -eq 512) { "$key.png" } else { "$key-32.png" }
        $img.Save((Join-Path $out $name), [System.Drawing.Imaging.ImageFormat]::Png)
        $img.Dispose()
    }
    Write-Host ("  {0}" -f $v.Name)
}
