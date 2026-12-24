# 打一个单文件发行版。发布只有一个 exe：
#
#   pwsh tools\pack.ps1
#
# 做三件事：
#   1. release 编译桌面端（不带 driver 特性 —— driver 是给自动化验收用的 stdin 通道，
#      正式包不该开这个口子）；
#   2. 把 target\release\solishadow.exe 拷成 dist\solishadow-x86_64-<版本>.exe；
#   3. 打印体积。
#
# 这一个 exe 两种用法：双击 = 图形界面；带参数 = 命令行
# （`solishadow-x86_64-0.2.0.exe scan D:\Photos`）。
param(
    [switch]$SkipBuild
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$version = (Select-String -Path 'Cargo.toml' -Pattern '^version\s*=\s*"(.+)"').Matches[0].Groups[1].Value
$name = "solishadow-x86_64-$version"
$dist = Join-Path $root 'dist'
$out = Join-Path $dist "$name.exe"

if (-not $SkipBuild) {
    Write-Host '编译 release（单文件，不含 driver）'
    cargo build --release -p solishadow-app
    if ($LASTEXITCODE -ne 0) { throw 'cargo build 失败' }
}

$src = Join-Path $root 'target\release\solishadow.exe'
if (-not (Test-Path $src)) { throw '缺 target\release\solishadow.exe，先跑一次不带 -SkipBuild 的打包' }

$null = New-Item -ItemType Directory -Force -Path $dist
Copy-Item $src $out -Force

Write-Host ''
'{0}  {1:N1} MB  {2:N0} 字节' -f $out.Substring($root.Length + 1), ((Get-Item $out).Length / 1MB), (Get-Item $out).Length
