# 生成「孤影」图标候选：每版出 256 px 与 32 px 两张，用于目视比稿。
# 只画纯色几何（不引入渐变/阴影），4 倍超采样后双三次缩小。
# 用法：pwsh tools\icon-candidates.ps1
param([string]$OutDir = "design\icon\candidates")

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
Add-Type -AssemblyName System.Drawing

$primary = [System.Drawing.Color]::FromArgb(255, 0x2f, 0x6f, 0xeb)
$ink = [System.Drawing.Color]::FromArgb(255, 0x1b, 0x3f, 0x9e)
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

function New-Canvas([int]$size) {
    $c = $size * $ss
    $bmp = [System.Drawing.Bitmap]::new($c, $c, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.Clear([System.Drawing.Color]::Transparent)
    return @{ Bmp = $bmp; G = $g; K = ($c / 512.0) }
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

function Add-Tile($c) {
    $k = $c.K
    $p = New-RoundRect 0 0 (512 * $k) (512 * $k) (116 * $k)
    $b = [System.Drawing.SolidBrush]::new($primary)
    $c.G.FillPath($b, $p)
    $b.Dispose(); $p.Dispose()
}

# ── A 多重曝光：三重鬼影越来越淡，最前一张是清晰的取景框 ──────────────
function Draw-A($c) {
    $k = $c.K
    Add-Tile $c
    $ghosts = @(
        @{ X = 58;  Y = 58;  S = 196; A = 52 },
        @{ X = 113; Y = 113; S = 196; A = 110 }
    )
    foreach ($gh in $ghosts) {
        $p = New-RoundRect ($gh.X * $k) ($gh.Y * $k) ($gh.S * $k) ($gh.S * $k) (46 * $k)
        $pen = [System.Drawing.Pen]::new([System.Drawing.Color]::FromArgb($gh.A, 255, 255, 255), (30 * $k))
        $pen.Alignment = [System.Drawing.Drawing2D.PenAlignment]::Center
        $c.G.DrawPath($pen, $p)
        $pen.Dispose(); $p.Dispose()
    }
    $fr = New-RoundRect (168 * $k) (168 * $k) (238 * $k) (238 * $k) (54 * $k)
    $fp = [System.Drawing.Pen]::new($white, (50 * $k))
    $fp.Alignment = [System.Drawing.Drawing2D.PenAlignment]::Center
    $c.G.DrawPath($fp, $fr)
    $fp.Dispose(); $fr.Dispose()
}

# ── B 焦点：一枚取景框 + 正中一个实心点（只留这一张）────────────────
function Draw-B($c) {
    $k = $c.K
    Add-Tile $c
    $fr = New-RoundRect (116 * $k) (116 * $k) (280 * $k) (280 * $k) (62 * $k)
    $pen = [System.Drawing.Pen]::new($white, (44 * $k))
    $pen.Alignment = [System.Drawing.Drawing2D.PenAlignment]::Center
    $c.G.DrawPath($pen, $fr)
    $pen.Dispose(); $fr.Dispose()
    $b = [System.Drawing.SolidBrush]::new($white)
    $c.G.FillEllipse($b, (200 * $k), (200 * $k), (112 * $k), (112 * $k))
    $b.Dispose()
}

# ── C 剪角：一枚实心相框，右下角被切掉一块，重复的那份已移除 ────────────
function Draw-C($c) {
    $k = $c.K
    Add-Tile $c
    $fr = New-RoundRect (110 * $k) (110 * $k) (292 * $k) (292 * $k) (64 * $k)
    $pen = [System.Drawing.Pen]::new($white, (52 * $k))
    $pen.Alignment = [System.Drawing.Drawing2D.PenAlignment]::Center
    $c.G.DrawPath($pen, $fr)
    $pen.Dispose(); $fr.Dispose()
    # 用底板色把右下角咬掉一个圆角方块，形成缺口
    $bite = New-RoundRect (318 * $k) (318 * $k) (140 * $k) (140 * $k) (34 * $k)
    $bb = [System.Drawing.SolidBrush]::new($primary)
    $c.G.FillPath($bb, $bite)
    $bb.Dispose(); $bite.Dispose()
}

$out = Join-Path $root $OutDir
$null = New-Item -ItemType Directory -Force -Path $out
foreach ($v in 'A', 'B', 'C') {
    foreach ($s in 256, 32) {
        $c = New-Canvas $s
        & "Draw-$v" $c
        $path = Join-Path $out ("cand-{0}-{1}.png" -f $v, $s)
        Save-Canvas $c $s $path
        Write-Host ("  {0} {1,3}px  {2}" -f $v, $s, $path.Substring($root.Length + 1))
    }
}
