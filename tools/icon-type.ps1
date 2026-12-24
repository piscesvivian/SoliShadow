# 字标（logotype / monogram）候选：用字形本身当图标，不再画相框。
#
# 四版：
#   T1  拉丁大写 S（拉丁名 SoliShadow 的首字母）
#   T2  汉字「壹」（中文名首字，微软雅黑 Bold）
#   T3  「影」的右半「彡」三笔斜线 —— 影子的条纹，也是"多重残影"的直写
#   T4  小写 s + 一条基线？先不做，改成「壹」压扁版（横平竖直，像印章）
#
# 每版出 256 px 与 32 px，32 px 丑的直接淘汰。
# 用法：pwsh tools\icon-type.ps1
param([string]$OutDir = "design\icon\candidates")

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
Add-Type -AssemblyName System.Drawing

$primary = [System.Drawing.Color]::FromArgb(255, 0x2f, 0x6f, 0xeb)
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

# 在 canvas 上画字：字体名 + 字号（512 视图单位）+ 水平/垂直微调
function Add-Glyph($g, [single]$k, [string]$text, [string]$font, [single]$em, [single]$dx, [single]$dy) {
    $fam = [System.Drawing.FontFamily]::new($font)
    $fp = [System.Drawing.Drawing2D.GraphicsPath]::new()
    # em 是 512 视图里的字高，EmSize 用 pt 无所谓，乘 k 之前先按 512 视图给
    $fp.AddString($text, $fam, [int][System.Drawing.FontStyle]::Bold, ($em * $k),
        [System.Drawing.PointF]::new(0, 0), [System.Drawing.StringFormat]::GenericTypographic)
    $b = $fp.GetBounds()
    $half = 256.0 * $k
    $offX = ($half - $b.X - $b.Width / 2) + $dx * $k
    $offY = ($half - $b.Y - $b.Height / 2) + $dy * $k
    $m = [System.Drawing.Drawing2D.Matrix]::new()
    $m.Translate($offX, $offY)
    $fp.Transform($m)
    $br = [System.Drawing.SolidBrush]::new($white)
    $g.FillPath($br, $fp)
    $br.Dispose(); $m.Dispose(); $fp.Dispose(); $fam.Dispose()
}



function New-Canvas([int]$size) {
    $c = $size * $ss
    $bmp = [System.Drawing.Bitmap]::new($c, $c, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAliasGridFit
    $g.Clear([System.Drawing.Color]::Transparent)
    $k = $c / 512.0
    $tile = New-RoundRect 0 0 $c $c (116 * $k)
    $b = [System.Drawing.SolidBrush]::new($primary)
    $g.FillPath($b, $tile)
    $b.Dispose(); $tile.Dispose()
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

# ── T1 拉丁大写 S ─────────────────────────────────────────────
function Draw-T1($c) { Add-Glyph $c.G $c.K 'S' 'Arial' 300 0 -6 }

# ── T2 汉字「壹」─────────────────────────────────────────────
function Draw-T2($c) { Add-Glyph $c.G $c.K '壹' 'Microsoft YaHei' 268 0 0 }

# ── T3 「影」的右半：彡（三笔自右上向左下的斜线）────────────────
function Draw-T3($c) {
    $k = $c.K
    $br = [System.Drawing.SolidBrush]::new($white)
    # 三笔：越往下越短，笔身 34，间距 54，整体从右上 390 拖到左下 130
    $strokes = @(
        @{ X = 232; Y = 118; W = 168 },
        @{ X = 196; Y = 232; W = 156 },
        @{ X = 160; Y = 346; W = 144 }
    )
    foreach ($s in $strokes) {
        # 斜笔：用平行四边形代替，角度 -34°
        $p = [System.Drawing.Drawing2D.GraphicsPath]::new()
        $w = $s.W; $x = $s.X; $y = $s.Y; $h = 34
        [System.Drawing.PointF[]]$pts = @(
            [System.Drawing.PointF]::new(($x + 44) * $k, $y * $k),
            [System.Drawing.PointF]::new(($x + 44 + $w) * $k, $y * $k),
            [System.Drawing.PointF]::new(($x + $w) * $k, ($y + $h) * $k),
            [System.Drawing.PointF]::new($x * $k, ($y + $h) * $k)
        )
        $p.AddPolygon($pts)
        $c.G.FillPath($br, $p)
        $p.Dispose()
    }
    $br.Dispose()
}

# ── T4 小写 s（圆头，比大写更亲和）──────────────────────────────
function Draw-T4($c) { Add-Glyph $c.G $c.K 's' 'Arial' 340 0 -10 }

$out = Join-Path $root $OutDir
$null = New-Item -ItemType Directory -Force -Path $out
foreach ($v in 'T1', 'T2', 'T3', 'T4') {
    foreach ($s in 256, 32) {
        $c = New-Canvas $s
        & "Draw-$v" $c
        $path = Join-Path $out ("type-{0}-{1}.png" -f $v, $s)
        Save-Canvas $c $s $path
        Write-Host ("  {0} {1,3}px  {2}" -f $v, $s, $path.Substring($root.Length + 1))
    }
}

# ── 精修版：T1b 更饱满的 S / T3b 圆头彡 / T5 框里一个 S ────────────────
function Draw-T1b($c) { Add-Glyph $c.G $c.K 'S' 'Arial' 330 0 -8 }

function Draw-T3b($c) {
    $k = $c.K
    $pen = [System.Drawing.Pen]::new($white, (36 * $k))
    $pen.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
    $pen.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
    # 三笔：起笔在右、收笔在左，长度递减，整体收在 140..390 的方框里
    $lines = @(
        @{ X1 = 384; Y1 = 132; X2 = 214; Y2 = 214 },
        @{ X1 = 360; Y1 = 236; X2 = 204; Y2 = 314 },
        @{ X1 = 336; Y1 = 340; X2 = 194; Y2 = 414 }
    )
    foreach ($l in $lines) {
        $c.G.DrawLine($pen, ($l.X1 * $k), ($l.Y1 * $k), ($l.X2 * $k), ($l.Y2 * $k))
    }
    $pen.Dispose()
}

function Draw-T5($c) {
    $k = $c.K
    $fr = New-RoundRect (108 * $k) (108 * $k) (296 * $k) (296 * $k) (66 * $k)
    $pen = [System.Drawing.Pen]::new($white, (30 * $k))
    $pen.Alignment = [System.Drawing.Drawing2D.PenAlignment]::Center
    $c.G.DrawPath($pen, $fr)
    $pen.Dispose(); $fr.Dispose()
    Add-Glyph $c.G $k 'S' 'Arial' 190 0 -4
}

foreach ($v in 'T1b', 'T3b', 'T5') {
    foreach ($s in 256, 32) {
        $c = New-Canvas $s
        & "Draw-$v" $c
        $path = Join-Path $out ("type-{0}-{1}.png" -f $v, $s)
        Save-Canvas $c $s $path
        Write-Host ("  {0} {1,3}px  {2}" -f $v, $s, $path.Substring($root.Length + 1))
    }
}