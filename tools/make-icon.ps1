# 「孤影 · SoliShadow」应用图标：主标 = 王羲之草书「影」的彩色版，一套走到底。
#
# 只用一个标（用户定的）：不再做"主标 + 小标"两套，任务栏、标题栏、exe、README 都用这枚。
#
# 缩到 16/32 px 还能认出是字，靠的是两件事：
#   1. 先按彩色笔画的范围把字裁紧（原图四周留白很大，直接缩等于把字缩得更小）；
#   2. 每个尺寸都从 1024 的母版一次性双三次缩小，不用"缩了再缩"。
#
# 用法：pwsh tools\make-icon.ps1
# 产出：
#   design\icon\main\ying-calligraphy-app-icon.png   （裁紧后的母版）
#   design\icon\app-icon-<size>.png                  （16/24/32/48/64/128/256）
#   design\icon\app-icon.svg                         （内嵌 PNG，给 README / 设计稿引用）
#   crates\solishadow-app\assets\app-icon.ico            （多尺寸打包，build.rs 嵌进 exe）
param(
    [string]$Master = "design\icon\main\ying-calligraphy-color.png",
    [string]$PngDir = "design\icon",
    [string]$Svg = "design\icon\app-icon.svg",
    [string]$Ico = "crates\solishadow-app\assets\app-icon.ico",
    [double]$Pad = 0.08
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
Add-Type -AssemblyName System.Drawing

$sizes = 16, 24, 32, 48, 64, 128, 256
$masterPath = Join-Path $root $Master

# ── 1. 量出字面范围（只认彩色/深色像素，纸底与边缘阴影不算）──────────
$src = [System.Drawing.Bitmap]::new($masterPath)
$minX = $src.Width; $minY = $src.Height; $maxX = 0; $maxY = 0
for ($y = 2; $y -lt $src.Height - 2; $y++) {
    for ($x = 2; $x -lt $src.Width - 2; $x++) {
        $c = $src.GetPixel($x, $y)
        $mx = [Math]::Max($c.R, [Math]::Max($c.G, $c.B))
        $mn = [Math]::Min($c.R, [Math]::Min($c.G, $c.B))
        if ((($mx - $mn) -gt 60) -or ($mx -lt 150)) {
            if ($x -lt $minX) { $minX = $x }; if ($x -gt $maxX) { $maxX = $x }
            if ($y -lt $minY) { $minY = $y }; if ($y -gt $maxY) { $maxY = $y }
        }
    }
}
if ($maxX -le $minX) { throw "没在 $Master 里找到彩色笔画" }

$bw = $maxX - $minX + 1
$bh = $maxY - $minY + 1
$side = [Math]::Max($bw, $bh) * (1.0 + $Pad * 2)
$cx = ($minX + $maxX) / 2.0
$cy = ($minY + $maxY) / 2.0
$cropX = [int][Math]::Max(0, [Math]::Round($cx - $side / 2))
$cropY = [int][Math]::Max(0, [Math]::Round($cy - $side / 2))
$cropW = [int][Math]::Min($src.Width - $cropX, [Math]::Round($side))
$cropH = [int][Math]::Min($src.Height - $cropY, [Math]::Round($side))
Write-Host ("  字面 {0}x{1}  裁切 {2},{3} {4}x{5}" -f $bw, $bh, $cropX, $cropY, $cropW, $cropH)

# 裁紧后的母版：1024 见方
$masterBox = [System.Drawing.Rectangle]::new($cropX, $cropY, $cropW, $cropH)
$masterBmp = [System.Drawing.Bitmap]::new(1024, 1024, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
$mg = [System.Drawing.Graphics]::FromImage($masterBmp)
$mg.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
$mg.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
$mg.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
$mg.DrawImage($src, [System.Drawing.Rectangle]::new(0, 0, 1024, 1024), $masterBox, [System.Drawing.GraphicsUnit]::Pixel)
$mg.Dispose()
$src.Dispose()

$appMasterPath = Join-Path $root 'design\icon\main\ying-calligraphy-app-icon.png'
$masterBmp.Save($appMasterPath, [System.Drawing.Imaging.ImageFormat]::Png)
Write-Host '  母版     design\icon\main\ying-calligraphy-app-icon.png'

# ── 2. 各尺寸 PNG（一律从 1024 母版一次缩小）────────────────────────
$pngDirPath = Join-Path $root $PngDir
$icoPath = Join-Path $root $Ico
$null = New-Item -ItemType Directory -Force -Path $pngDirPath, (Split-Path -Parent $icoPath)

$pngs = [System.Collections.Generic.List[object]]::new()
foreach ($s in $sizes) {
    $bmp = [System.Drawing.Bitmap]::new($s, $s, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
    $g.DrawImage($masterBmp, [System.Drawing.Rectangle]::new(0, 0, $s, $s))
    $g.Dispose()
    $path = Join-Path $pngDirPath ("app-icon-{0}.png" -f $s)
    $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    $pngs.Add([pscustomobject]@{ Size = $s; Path = $path })
    Write-Host ("  {0,3}px  {1}" -f $s, $path.Substring($root.Length + 1))
}

# ── 3. SVG：内嵌 256 的 PNG，体积小又保真 ───────────────────────────
$b64 = [Convert]::ToBase64String([IO.File]::ReadAllBytes((Join-Path $pngDirPath 'app-icon-256.png')))
$svgPath = Join-Path $root $Svg
$sb = [System.Text.StringBuilder]::new()
[void]$sb.AppendLine('<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 512 512" width="512" height="512" role="img" aria-label="孤影 SoliShadow">')
[void]$sb.AppendLine('  <title>孤影 · SoliShadow</title>')
[void]$sb.AppendLine('  <!-- 主标：王羲之草书「影」彩色版（朱砂 / 藤黄 / 花青）；位图源 design/icon/main/ying-calligraphy-color.png -->')
[void]$sb.AppendLine("  <image x=""0"" y=""0"" width=""512"" height=""512"" xlink:href=""data:image/png;base64,$b64""/>")
[void]$sb.AppendLine('</svg>')
[IO.File]::WriteAllText($svgPath, $sb.ToString(), (New-Object Text.UTF8Encoding($false)))
Write-Host ("  SVG      design\icon\app-icon.svg（内嵌 256 PNG，{0} 字节）" -f (Get-Item $svgPath).Length)

# ── 4. 打包 ICO ─────────────────────────────────────────────────────
$blobs = foreach ($p in $pngs) { , [IO.File]::ReadAllBytes($p.Path) }
$fs = [IO.File]::Create($icoPath)
$bwr = [IO.BinaryWriter]::new($fs)
$bwr.Write([UInt16]0); $bwr.Write([UInt16]1); $bwr.Write([UInt16]$pngs.Count)
$offset = 6 + 16 * $pngs.Count
for ($i = 0; $i -lt $pngs.Count; $i++) {
    $s = $pngs[$i].Size
    $bwr.Write([Byte]$(if ($s -ge 256) { 0 } else { $s }))
    $bwr.Write([Byte]$(if ($s -ge 256) { 0 } else { $s }))
    $bwr.Write([Byte]0); $bwr.Write([Byte]0)
    $bwr.Write([UInt16]1); $bwr.Write([UInt16]32)
    $bwr.Write([UInt32]$blobs[$i].Length); $bwr.Write([UInt32]$offset)
    $offset += $blobs[$i].Length
}
foreach ($b in $blobs) { $bwr.Write($b) }
$bwr.Dispose(); $fs.Dispose()
Write-Host ("  ICO      {0}（{1} 帧，{2} 字节）" -f $icoPath.Substring($root.Length + 1), $pngs.Count, (Get-Item $icoPath).Length)

$masterBmp.Dispose()
