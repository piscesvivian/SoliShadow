# 方向一「影 S」的配色方向：同一套几何，换四个底色。
#
# 蓝不是唯一的选择，而且它不是中性的 —— 蓝色是所有"效率工具"的默认色，
# 泯然众人。这里给四组都偏"影/胶片/印章"的底色，全部用白色字标，
# 重影用同色相、40% 透明的白，保证任何底色上都成立。
#
# 用法：pwsh tools\icon-colorways.ps1
param([string]$OutDir = "design\icon\colorways")

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
Add-Type -AssemblyName System.Drawing

$white = [System.Drawing.Color]::White
$ss = 4

# 四组配色：名字 → 底色
$palette = [ordered]@{
    'ink'       = @{ Hex = '#1B1F24'; Name = '墨黑'; R = 0x1B; G = 0x1F; B = 0x24 }
    'vermilion' = @{ Hex = '#C0412B'; Name = '朱砂'; R = 0xC0; G = 0x41; B = 0x2B }
    'pine'      = @{ Hex = '#17564A'; Name = '松绿'; R = 0x17; G = 0x56; B = 0x4A }
    'ochre'     = @{ Hex = '#8A5A2B'; Name = '赭石'; R = 0x8A; G = 0x5A; B = 0x2B }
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

function Draw-One($g, [single]$k, [System.Drawing.Color]$bg) {
    # 重影：同形，右上错开 14，白色 40%
    $ghost = Get-GlyphPath 'S' 'Arial' (300 * $k)
    Place-Glyph $ghost $k 14 -14
    $gb = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(104, 255, 255, 255))
    $g.FillPath($gb, $ghost)
    $gb.Dispose(); $ghost.Dispose()

    # 前一份：先用底色描一圈光晕切开两层，再填白
    $solid = Get-GlyphPath 'S' 'Arial' (300 * $k)
    Place-Glyph $solid $k -6 6
    $halo = [System.Drawing.Pen]::new($bg, (26 * $k))
    $halo.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Round
    $g.DrawPath($halo, $solid)
    $halo.Dispose()
    $wb = [System.Drawing.SolidBrush]::new($white)
    $g.FillPath($wb, $solid)
    $wb.Dispose(); $solid.Dispose()
}

$out = Join-Path $root $OutDir
$null = New-Item -ItemType Directory -Force -Path $out

foreach ($key in $palette.Keys) {
    $p = $palette[$key]
    $bg = [System.Drawing.Color]::FromArgb(255, $p.R, $p.G, $p.B)
    foreach ($size in 512, 32) {
        $c = $size * $ss
        $bmp = [System.Drawing.Bitmap]::new($c, $c, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
        $g = [System.Drawing.Graphics]::FromImage($bmp)
        $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
        $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
        $g.Clear([System.Drawing.Color]::Transparent)
        $k = $c / 512.0
        $tile = New-RoundRect 0 0 $c $c (116 * $k)
        $tb = [System.Drawing.SolidBrush]::new($bg)
        $g.FillPath($tb, $tile)
        $tb.Dispose(); $tile.Dispose()

        Draw-One $g $k $bg
        $g.Dispose()

        $dst = [System.Drawing.Bitmap]::new($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
        $og = [System.Drawing.Graphics]::FromImage($dst)
        $og.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
        $og.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
        $og.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
        $og.Clear([System.Drawing.Color]::Transparent)
        $og.DrawImage($bmp, [System.Drawing.Rectangle]::new(0, 0, $size, $size))
        $og.Dispose(); $bmp.Dispose()

        $name = if ($size -eq 512) { "$key.png" } else { "$key-32.png" }
        $dst.Save((Join-Path $out $name), [System.Drawing.Imaging.ImageFormat]::Png)
        $dst.Dispose()
    }
    Write-Host ("  {0} {1}  design\icon\colorways\{2}.png" -f $p.Name, $p.Hex, $key)
}
