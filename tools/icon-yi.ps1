# 「壹」字标：把中文名首字直接当图标。
#
# 出三张：黑白造型稿（白底黑壹）、品牌色稿（主色方砖 + 白壹）、以及 32 px 小尺寸稿
# —— 汉字笔画多，小尺寸是它的生死线，必须单独看一张。
#
# 字面取微软雅黑 Bold；「壹」本身是方字，横向 12 画全部平直，所以放大到贴边也不会
# 破掉方砖的圆角。要改的是三个数：字面高、字面宽（横向压缩比）、整体纵向位置。
#
# 用法：pwsh tools\icon-yi.ps1
param([string]$OutDir = "design\icon\yi")

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
Add-Type -AssemblyName System.Drawing

$primary = [System.Drawing.Color]::FromArgb(255, 0x2f, 0x6f, 0xeb)
$ink = [System.Drawing.Color]::FromArgb(255, 0x11, 0x11, 0x11)
$white = [System.Drawing.Color]::White
$ss = 4

# 字面参数（512 视图）：高、横向压缩、纵向微调
$faceEm = 320
$faceSqueeze = 0.94
$faceDy = 0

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

function New-Canvas([int]$size, [System.Drawing.Color]$bg, [bool]$tile) {
    $c = $size * $ss
    $bmp = [System.Drawing.Bitmap]::new($c, $c, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.Clear([System.Drawing.Color]::Transparent)
    $k = $c / 512.0
    $b = [System.Drawing.SolidBrush]::new($bg)
    if ($tile) {
        $p = New-RoundRect 0 0 $c $c (116 * $k)
        $g.FillPath($b, $p); $p.Dispose()
    } else {
        $g.FillRectangle($b, 0, 0, $c, $c)
    }
    $b.Dispose()
    return @{ Bmp = $bmp; G = $g; K = $k }
}

function Save-Canvas($c, [int]$size, [string]$path) {
    $c.G.Dispose()
    $out = [System.Drawing.Bitmap]::new($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $og = [System.Drawing.Graphics]::FromImage($out)
    $og.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $og.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $og.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
    $og.Clear([System.Drawing.Color]::Transparent)
    $og.DrawImage($c.Bmp, [System.Drawing.Rectangle]::new(0, 0, $size, $size))
    $og.Dispose()
    $out.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
    $out.Dispose(); $c.Bmp.Dispose()
}

# 画「壹」：先按 512 视图拿字形轮廓，横向压一点再居中
function Draw-Yi($c, [System.Drawing.Color]$fg) {
    $k = $c.K
    $fam = [System.Drawing.FontFamily]::new('Microsoft YaHei')
    $fp = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $fp.AddString('壹', $fam, [int][System.Drawing.FontStyle]::Bold, ($faceEm * $k),
        [System.Drawing.PointF]::new(0, 0), [System.Drawing.StringFormat]::GenericTypographic)
    $fam.Dispose()

    $b = $fp.GetBounds()
    $m = [System.Drawing.Drawing2D.Matrix]::new()
    # 先移到原点，再横向压缩（以字面中心为轴），最后摆到画布中心
    $m.Translate(-$b.X, -$b.Y)
    $fp.Transform($m)
    $m.Dispose()

    $b2 = $fp.GetBounds()
    $sx = $faceSqueeze
    $m = [System.Drawing.Drawing2D.Matrix]::new($sx, 0, 0, 1, 0, 0)
    $fp.Transform($m)
    $m.Dispose()

    $b3 = $fp.GetBounds()
    $m = [System.Drawing.Drawing2D.Matrix]::new()
    $m.Translate(
        ((256.0 * $k) - $b3.Width / 2),
        ((256.0 * $k) - $b3.Height / 2) + $faceDy * $k
    )
    $fp.Transform($m)
    $m.Dispose()

    $br = [System.Drawing.SolidBrush]::new($fg)
    $c.G.FillPath($br, $fp)
    $br.Dispose(); $fp.Dispose()
}

$out = Join-Path $root $OutDir
$null = New-Item -ItemType Directory -Force -Path $out

$jobs = @(
    @{ Name = 'yi-monochrome'; Size = 512; Bg = $white;   Tile = $false; Fg = $ink;   Note = '壹 黑白造型稿' },
    @{ Name = 'yi-brand';      Size = 512; Bg = $primary; Tile = $true;  Fg = $white; Note = '壹 品牌色稿' },
    @{ Name = 'yi-brand-32';   Size = 32;  Bg = $primary; Tile = $true;  Fg = $white; Note = '壹 32 px 考场' },
    @{ Name = 'yi-brand-16';   Size = 16;  Bg = $primary; Tile = $true;  Fg = $white; Note = '壹 16 px 考场' }
)

foreach ($j in $jobs) {
    $c = New-Canvas $j.Size $j.Bg $j.Tile
    Draw-Yi $c $j.Fg
    $path = Join-Path $out ("{0}.png" -f $j.Name)
    Save-Canvas $c $j.Size $path
    Write-Host ("  {0}  {1}" -f $j.Note, $path.Substring($root.Length + 1))
}
