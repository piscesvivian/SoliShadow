# 前缀读取策略基准 —— 一次跑完，跑完即清理。
#
# 用法（在仓库根目录）：
#   pwsh tools\prefix-bench.ps1                     # 在系统临时目录里造一份数据，跑一轮，删掉
#   pwsh tools\prefix-bench.ps1 -Keep               # 同上，但保留临时目录（方便复跑）
#   pwsh tools\prefix-bench.ps1 -Dir D:\photos      # 只读测量已有目录，不造任何文件
#
# 设计约束（来自真实反馈，别改）：
#   * **不在任何盘根、任何已有目录里create文件夹或样例文件**。要么用 $env:TEMP 下的
#     一次性目录，要么只读复用用户已有的目录。
#   * **只跑一轮**。-Repeat 默认 1：结论表用第一遍（最冷那遍）的数字，
#     反复重跑只会让数据变热、把差异抹平。
#   * 临时目录在 finally 里删掉，异常退出也删。
param(
    [string]$Dir = '',
    [int]$Groups = 1500,
    [int]$Unique = 1500,
    [int64]$Size = 131072,
    [int]$Repeat = 1,
    [string]$Out = 'docs\scan-perf\latest.json',
    [switch]$Keep
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$exe = Join-Path $root 'tools\prefix-bench\target\release\prefix-bench.exe'
Write-Host '== 构建基准（release）'
& cargo build --release --manifest-path (Join-Path $root 'tools\prefix-bench\Cargo.toml') | Out-Null
if ($LASTEXITCODE -ne 0) { throw '基准构建失败' }

$madeTemp = $false
if ([string]::IsNullOrWhiteSpace($Dir)) {
    $Dir = Join-Path $env:TEMP ('prefix-bench-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
    $madeTemp = $true
    Write-Host "== 造数据 $Dir（$Groups 组 + $Unique 独苗，目标 $([math]::Round($Size/1KB)) KB）"
    & $exe gen --dir $Dir --groups $Groups --unique $Unique --size $Size
    if ($LASTEXITCODE -ne 0) { throw '造数据失败' }
} else {
    Write-Host "== 只读测量已有目录 $Dir（不写任何文件）"
}

try {
    $label = if ($madeTemp) { 'synthetic' } else { 'realdir' }
    $outPath = if ([IO.Path]::IsPathRooted($Out)) { $Out } else { Join-Path $root $Out }
    & $exe run --dir $Dir --repeat $Repeat --label $label --out $outPath
    if ($LASTEXITCODE -ne 0) { throw '测量失败' }
    Write-Host "== 结果 JSON：$outPath"
}
finally {
    if ($madeTemp -and -not $Keep) {
        if (Test-Path -LiteralPath $Dir) {
            Remove-Item -LiteralPath $Dir -Recurse -Force
            Write-Host "== 已删除临时目录 $Dir"
        }
    } elseif ($madeTemp) {
        Write-Host "== 保留 $Dir"
    }
}
