# 「孤影 · SoliShadow」应用图标：两个创意方向 × 黑白造型稿 / 品牌色稿。
#
# 方向一「影 S」：字图共形 —— 大写字标 S 打两份，前一份实心，后一份向右上错开、
#   降透明度当"影"。字与影同一个外形，所以影是真的影，不是另一个图形。
# 方向二「彡」：字形取「影」的右半三笔，右上一个方向斜切，长度递减、端点圆，
#   读起来是三道残影，也正好是"只剩一道"的反面。
#
# 黑白稿：白底黑标，只看剪影与字腔。
# 品牌色稿：--primary #2f6feb 圆角方砖 + 白标，就是装进 exe、上任务栏的那一版。
#
# 用法：pwsh tools\icon-directions.ps1
param([string]$OutDir = "design\icon\directions")

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
Add-Type -AssemblyName System.Drawing

$primary = [System.Drawing.Color]::FromArgb(255, 0x2f, 0x6f, 0xeb)
$ink = [System.Drawing.Color]::FromArgb(255, 0x11, 0x11, 0x11)
$white = [System.Drawing.Color]::White
$ss = 4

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

# 画布：-Tile 时铺圆角方砖（品牌色稿），否则整块纯色底（黑白稿）
function New-Canvas([int]$size, [System.Drawing.Color]$bg, [bool]$tile) {
    $c = $size * $ss
    $bmp = [System.Drawing.Bitmap]::new($c, $c, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.Clear([System.Drawing.Color]::Transparent)
    $k = $c / 512.0
    $brush = [System.Drawing.SolidBrush]::new($bg)
    if ($tile) {
        $p = New-RoundRect 0 0 $c $c (116 * $k)
        $g.FillPath($brush, $p)
        $p.Dispose()
    } else {
        $g.FillRectangle($brush, 0, 0, $c, $c)
    }
    $brush.Dispose()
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

# 取一层字形轮廓（512 视图，em 高 $em，先摆到原点）
function Get-GlyphPath([string]$text, [string]$font, [single]$em) {
    $fam = [System.Drawing.FontFamily]::new($font)
    $fp = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $fp.AddString($text, $fam, [int][System.Drawing.FontStyle]::Bold, $em,
        [System.Drawing.PointF]::new(0, 0), [System.Drawing.StringFormat]::GenericTypographic)
    $fam.Dispose()
    return $fp
}

# 把路径摆到画布中心，再整体平移 (dx,dy)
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

function Fill-Path($g, $path, [System.Drawing.Color]$color) {
    $b = [System.Drawing.SolidBrush]::new($color)
    $g.FillPath($b, $path)
    $b.Dispose()
}

# ── 方向一：影 S（字与影同形）────────────────────────────────────
function Draw-One($c, [System.Drawing.Color]$fg, [System.Drawing.Color]$bg) {
    $k = $c.K
    $ghost = Get-GlyphPath 'S' 'Arial' (300 * $k)
    Place-Glyph $ghost $k 14 -14
    $a = [System.Drawing.Color]::FromArgb(104, $fg.R, $fg.G, $fg.B)
    Fill-Path $c.G $ghost $a
    $ghost.Dispose()

    # 前一份先拿底色描一圈"光晕"，把重影从字腔和边上切开 —— 不然两层的轮廓在
    # 字腔里对不齐，看着像没对准的印刷事故而不是故意的错位套印。
    $solid = Get-GlyphPath 'S' 'Arial' (300 * $k)
    Place-Glyph $solid $k -6 6
    $halo = [System.Drawing.Pen]::new($bg, (26 * $k))
    $halo.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Round
    $c.G.DrawPath($halo, $solid)
    $halo.Dispose()
    Fill-Path $c.G $solid $fg
    $solid.Dispose()
}

# ── 方向二：彡（三笔斜切，长度递减）─────────────────────────────
function Draw-Two($c, [System.Drawing.Color]$fg) {
    $k = $c.K
    $pen = [System.Drawing.Pen]::new($fg, (38 * $k))
    $pen.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
    $pen.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
    $lines = @(
        @{ X1 = 392; Y1 = 118; X2 = 214; Y2 = 206 },
        @{ X1 = 366; Y1 = 226; X2 = 204; Y2 = 308 },
        @{ X1 = 340; Y1 = 334; X2 = 194; Y2 = 410 }
    )
    foreach ($l in $lines) {
        $c.G.DrawLine($pen, ($l.X1 * $k), ($l.Y1 * $k), ($l.X2 * $k), ($l.Y2 * $k))
    }
    $pen.Dispose()
}

$out = Join-Path $root $OutDir
$null = New-Item -ItemType Directory -Force -Path $out

$jobs = @(
    @{ Name = '1a-monochrome'; Dir = 'one'; Bg = $white;   Tile = $false; Fg = $ink;     Note = '方向一 黑白造型稿' },
    @{ Name = '1b-brand';      Dir = 'one'; Bg = $primary; Tile = $true;  Fg = $white;   Note = '方向一 品牌色稿' },
    @{ Name = '2a-monochrome'; Dir = 'two'; Bg = $white;   Tile = $false; Fg = $ink;     Note = '方向二 黑白造型稿' },
    @{ Name = '2b-brand';      Dir = 'two'; Bg = $primary; Tile = $true;  Fg = $white;   Note = '方向二 品牌色稿' }
)

foreach ($j in $jobs) {
    $c = New-Canvas 512 $j.Bg $j.Tile
    if ($j.Dir -eq 'one') { Draw-One $c $j.Fg $j.Bg } else { Draw-Two $c $j.Fg }
    $path = Join-Path $out ("{0}.png" -f $j.Name)
    Save-Canvas $c 512 $path

    # 再落一张 32 px 的：任务栏小图标才是这套稿子的真正考场。
    $c2 = New-Canvas 32 $j.Bg $j.Tile
    if ($j.Dir -eq 'one') { Draw-One $c2 $j.Fg $j.Bg } else { Draw-Two $c2 $j.Fg }
    Save-Canvas $c2 32 (Join-Path $out ("{0}-32.png" -f $j.Name))

    Write-Host ("  {0}  {1}" -f $j.Note, $path.Substring($root.Length + 1))
}
