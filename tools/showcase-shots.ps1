# 抓 gpui-kit-showcases 用的三张预览：扫描设置 → 扫描进度 → 结果。
#
# 全部来自一次真实扫描：SOLISHADOW_DEMO 只负责把真实目录填进位置列表（DEMO_HOLD=1 停在设置页），
# 点「Start scan」之后所有数字都是应用自己算出来的，不走任何 SOLISHADOW_DEMO_* 示例数据。
#
# 截图是驱动 framebuffer 直出（本机 200% → 2×），不缩、不裁：评审要求原分辨率整窗。
#
# 用法：pwsh tools\showcase-shots.ps1 -Scan "G:\dirA;G:\dirB"
param(
    [Parameter(Mandatory = $true)][string]$Scan,
    [string]$Exe = "target\debug\solishadow.exe",
    [string]$OutDir = "showcase-shots",
    [string]$Size = "1600x1000",
    [ValidateSet('zh', 'en')][string]$Lang = 'en',
    # 进度页要多抓几张：这两万多个文件在 NVMe 上两秒就扫完，只有最前面几百毫秒
    # 能抓到"正在进行"，所以按毫秒级连拍，事后挑一张进度没走完的。
    # 连拍几张：一次驱动截图本身就要几百毫秒（3200×2000 编码），
    # 所以「不等」连拍出来的画面天然落在扫描中途，事后挑一张进度没走完的。
    [int[]]$ProgressAt = @(0, 0, 0, 0)
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
Add-Type -AssemblyName System.Drawing
if (-not (Test-Path $Exe)) { throw "找不到 $Exe，先 cargo build -p solishadow-app --features driver" }
$outPath = Join-Path $root $OutDir
$null = New-Item -ItemType Directory -Force -Path $outPath

$sandbox = Join-Path $env:TEMP ("solishadow-showcase-" + $PID)
$null = New-Item -ItemType Directory -Force -Path $sandbox

$env:LOCALAPPDATA = $sandbox
$env:GPUI_KIT_DRIVER = 'stdin'
$env:GPUI_KIT_DRIVER_SIZE = $Size
$env:SOLISHADOW_QUIET = '1'
$env:SOLISHADOW_THEME = 'light'
$env:SOLISHADOW_LANG = $Lang
$env:SOLISHADOW_DEMO = $Scan
$env:SOLISHADOW_DEMO_HOLD = '1'
foreach ($k in 'SOLISHADOW_DEMO_SETUP', 'SOLISHADOW_DEMO_RESULTS', 'SOLISHADOW_DEMO_PROGRESS', 'SOLISHADOW_DEMO_CACHE') {
    Remove-Item "Env:$k" -ErrorAction SilentlyContinue
}

$setup = Join-Path $sandbox 'setup.png'
$cmds = [System.Collections.Generic.List[string]]::new()
$cmds.Add('wait 2500')
# 先选中全量确认再截图，设置页展示的档位与后面这轮扫描一致。
$cmds.Add('click label:"Full hash"')
$cmds.Add('wait 400')
$cmds.Add("screenshot $setup")
$cmds.Add('click id:start-scan-btn')
$i = 0
foreach ($ms in $ProgressAt) {
    if ($ms -gt 0) { $cmds.Add("wait $ms") }
    $cmds.Add("screenshot " + (Join-Path $sandbox ("progress$i.png")))
    $i++
}
# 扫完自动落到结果页；留够时间让哈希、缩略图和分组都刷完。
$cmds.Add('wait 20000')
$results = Join-Path $sandbox 'results.png'
$cmds.Add("screenshot $results")
# 扫得快的时候中途一帧都抓不到（缓存命中后整轮不到两秒），再回进度页拍一张
# 本轮完成后的真实统计 —— 数字同样来自这次扫描，只是状态是"已完成"。
$cmds.Add('click label:"Scan progress"')
$cmds.Add('wait 600')
$cmds.Add("screenshot " + (Join-Path $sandbox 'progress_done.png'))
# 回设置页再拍一张：右栏「预计开销」这时用的是这一轮真实字节量，不再是「—」。
$cmds.Add('click label:"Scan settings"')
$cmds.Add('wait 600')
$cmds.Add("screenshot " + (Join-Path $sandbox 'setup_after.png'))
$cmds.Add('quit')

Write-Host '驱动输出：'
$log = ($cmds -join "`n") | & (Join-Path $root $Exe) 2>&1
$log | ForEach-Object { "  $_" }

Copy-Item $setup (Join-Path $outPath 'setup.png') -Force
Copy-Item $results (Join-Path $outPath 'results.png') -Force
Copy-Item (Join-Path $sandbox 'progress_done.png') (Join-Path $outPath 'progress_done.png') -Force
Copy-Item (Join-Path $sandbox 'setup_after.png') (Join-Path $outPath 'setup_after.png') -Force
for ($j = 0; $j -lt $ProgressAt.Count; $j++) {
    Copy-Item (Join-Path $sandbox "progress$j.png") (Join-Path $outPath ("progress$j.png")) -Force
}

foreach ($f in Get-ChildItem $outPath -Filter *.png) {
    $img = [System.Drawing.Image]::FromFile($f.FullName)
    Write-Host ("  {0,-13} {1}x{2}  {3:N0} KB" -f $f.Name, $img.Width, $img.Height, ($f.Length / 1KB))
    $img.Dispose()
}

Remove-Item Env:SOLISHADOW_DEMO, Env:SOLISHADOW_DEMO_HOLD, Env:SOLISHADOW_PAGE, Env:SOLISHADOW_QUIET, Env:SOLISHADOW_THEME, Env:SOLISHADOW_LANG -ErrorAction SilentlyContinue
Remove-Item Env:GPUI_KIT_DRIVER, Env:GPUI_KIT_DRIVER_SIZE -ErrorAction SilentlyContinue
