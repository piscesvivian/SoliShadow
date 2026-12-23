# 方向一「影 S」的彩色方案：底不再是"一块纯色板"。
#
# 关键做法（和单色版不同）：
#   重影要和字标之间留一圈"底色缝"，纯色底时那圈缝直接刷底色就行；
#   底变成渐变/斜切之后，刷任何单一颜色都会在别处露馅（出现一圈对不上的描边，
#   看着像贴纸）。所以这里改成"把底重新贴回那圈缝"：
#     1. 先画一张只有底的干净图 clean
#     2. 在底上画白 40% 的重影
#     3. 用字标轮廓加粗后的区域当遮罩，把 clean 的底贴回去 —— 缝里就是真实的渐变
#     4. 最后压上白色字标
#
# 四组：珊瑚→朱砂 / 紫→洋红 / 青→松绿（45° 线性渐变），以及 朱砂·墨黑 斜切。
#
# 用法：pwsh tools\icon-gradients.ps1
param([string]$OutDir = "design\icon\colorful")

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
Add-Type -AssemblyName System.Drawing

$white = [System.Drawing.Color]::White
$ss = 4

$schemes = [ordered]@{
    'coral'    = @{ Name = '珊瑚→朱砂';    A = '#FF8A5B'; B = '#B8331F'; Mode = 'grad' }
    'violet'   = @{ Name = '紫→洋红';      A = '#4B2FD0'; B = '#D6316F'; Mode = 'grad' }
    'teal'     = @{ Name = '青→松绿';      A = '#19B3A6'; B = '#0F4F49'; Mode = 'grad' }
    'diagonal' = @{ Name = '朱砂/墨黑斜切'; A = '#C0412B'; B = '#1B1F24'; Mode = 'split' }
}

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

function Get-GlyphPath([string]$text, [string]$font, [single]$em) {
    $fam = [System.Drawing.FontFamily]::new($font)
    $fp = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $fp.AddString($text, $fam, [int][System.Drawing.FontStyle]::Bold, $em,
        [System.Drawing.PointF]::new(0, 0), [System.Drawing.StringFormat]::GenericTypographic)
    $fam.Dispose()
    return $fp
}

function Place-Glyph($path, [single]$k, [single]$dx, [single]$dy) {
    $b = $path.GetBounds()
    $m = [System.Drawing.Drawing2D.Matrix]::new()
    $m.Translate(
        ((256.0 * $k) - $b.X - $b.Width / 2) + $dx * $k,
        ((256.0 * $k) - $b.Y - $b.Height / 2) + $dy * $k
    )
    $path.Transform($m)
    $m.Dispose()
}

# 底色：渐变或 45° 斜切，都裁进圆角方砖
function Fill-Base($g, [single]$c, [single]$k, $scheme) {
    $ca = Convert-Hex $scheme.A
    $cb = Convert-Hex $scheme.B

    $mask = New-RoundRect 0 0 $c $c (116 * $k)
    $region = [System.Drawing.Region]::new($mask)
    $g.SetClip($region, [System.Drawing.Drawing2D.CombineMode]::Replace)

    if ($scheme.Mode -eq 'grad') {
        $brush = [System.Drawing.Drawing2D.LinearGradientBrush]::new(
            [System.Drawing.PointF]::new(0, 0),
            [System.Drawing.PointF]::new($c, $c),
            $ca, $cb
        )
        $brush.GammaCorrection = $true
        $g.FillRectangle($brush, 0, 0, $c, $c)
        $brush.Dispose()
    } else {
        $ba = [System.Drawing.SolidBrush]::new($ca)
        $bb = [System.Drawing.SolidBrush]::new($cb)
        $g.FillRectangle($ba, 0, 0, $c, $c)
        [System.Drawing.PointF[]]$tri = @(
            [System.Drawing.PointF]::new($c, 0),
            [System.Drawing.PointF]::new($c, $c),
            [System.Drawing.PointF]::new(0, $c)
        )
        $g.FillPolygon($bb, $tri)
        $ba.Dispose(); $bb.Dispose()
    }

    $g.ResetClip()
    $region.Dispose(); $mask.Dispose()
}

function New-Canvas([int]$c) {
    $bmp = [System.Drawing.Bitmap]::new($c, $c, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.Clear([System.Drawing.Color]::Transparent)
    return @($bmp, $g)
}

function Render([single]$c, $scheme) {
    $k = $c / 512.0

    # 1) 干净的底
    $clean, $gc = New-Canvas $c
    Fill-Base $gc $c $k $scheme
    $gc.Dispose()

    # 2) 在底上画重影
    $bmp, $g = New-Canvas $c
    $g.DrawImageUnscaled($clean, 0, 0)
    $ghost = Get-GlyphPath 'S' 'Arial' (300 * $k)
    Place-Glyph $ghost $k 14 -14
    $gb = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(104, 255, 255, 255))
    $g.FillPath($gb, $ghost)
    $gb.Dispose(); $ghost.Dispose()

    # 3) 字标轮廓加粗 26 当遮罩，把干净底贴回去 —— 缝里就是真实渐变/斜切
    $solid = Get-GlyphPath 'S' 'Arial' (300 * $k)
    Place-Glyph $solid $k -6 6

    $halo = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $halo.AddPath($solid, $false)
    $hp = [System.Drawing.Pen]::new($white, (26 * $k))
    $hp.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Round
    $halo.Widen($hp)
    $hp.Dispose()

    $region = [System.Drawing.Region]::new($halo)
    $g.SetClip($region, [System.Drawing.Drawing2D.CombineMode]::Replace)
    $g.DrawImageUnscaled($clean, 0, 0)
    $g.ResetClip()
    $region.Dispose(); $halo.Dispose()

    # 4) 白色字标
    $wb = [System.Drawing.SolidBrush]::new($white)
    $g.FillPath($wb, $solid)
    $wb.Dispose(); $solid.Dispose()

    $g.Dispose(); $clean.Dispose()
    return $bmp
}

$out = Join-Path $root $OutDir
$null = New-Item -ItemType Directory -Force -Path $out

foreach ($key in $schemes.Keys) {
    $s = $schemes[$key]
    $big = Render (512 * $ss) $s

    foreach ($size in 512, 32) {
        $dst = [System.Drawing.Bitmap]::new($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
        $og = [System.Drawing.Graphics]::FromImage($dst)
        $og.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
        $og.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
        $og.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
        $og.Clear([System.Drawing.Color]::Transparent)
        $og.DrawImage($big, [System.Drawing.Rectangle]::new(0, 0, $size, $size))
        $og.Dispose()

        $name = if ($size -eq 512) { "$key.png" } else { "$key-32.png" }
        $dst.Save((Join-Path $out $name), [System.Drawing.Imaging.ImageFormat]::Png)
        $dst.Dispose()
    }

    $big.Dispose()
    Write-Host ("  {0}  {1} → {2}" -f $s.Name, $s.A, $s.B)
}
