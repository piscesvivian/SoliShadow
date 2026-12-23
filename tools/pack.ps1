# 打一个能直接发给别人试用的 Windows 包。
#
#   pwsh tools\pack.ps1
#
# 做三件事：
#   1. release 编译 CLI（solune.exe）和桌面端（solune-app.exe），不带 driver 特性 ——
#      driver 是给自动化验收用的 stdin 通道，正式包不该开这个口子；
#   2. 把两个 exe + README + LICENSE + 图标摆进 dist\solune-<版本>-win64\；
#   3. 压成 dist\solune-<版本>-win64.zip，并打印体积。
param(
    [switch]$SkipBuild
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$version = (Select-String -Path 'Cargo.toml' -Pattern '^version\s*=\s*"(.+)"').Matches[0].Groups[1].Value
$name = "solune-$version-win64"
$dist = Join-Path $root 'dist'
$stage = Join-Path $dist $name
$zip = Join-Path $dist "$name.zip"

if (-not $SkipBuild) {
    Write-Host '�� 编译 release（CLI + 桌面端，不带 driver）'
    cargo build --release -p solune-cli -p solune-app
    if ($LASTEXITCODE -ne 0) { throw 'cargo build 失败' }
}

$exes = @(
    @{ Src = 'target\release\solune.exe';     Name = 'solune.exe' },
    @{ Src = 'target\release\solune-app.exe'; Name = 'solune-app.exe' }
)
foreach ($e in $exes) {
    if (-not (Test-Path (Join-Path $root $e.Src))) { throw "缺 $($e.Src)，先跑一次不带 -SkipBuild 的打包" }
}

if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
$null = New-Item -ItemType Directory -Force -Path $stage

foreach ($e in $exes) { Copy-Item (Join-Path $root $e.Src) (Join-Path $stage $e.Name) }
Copy-Item (Join-Path $root 'README.md') (Join-Path $stage 'README.md')
Copy-Item (Join-Path $root 'LICENSE') (Join-Path $stage 'LICENSE')
Copy-Item (Join-Path $root 'design\icon\app-icon-256.png') (Join-Path $stage 'app-icon.png')

# 给拿到包的人一张纸条：这玩意儿会删文件，先小范围试
$readme = @"
壹影 · Solune $version  （Windows x64，免安装）

怎么跑
  双击 solune-app.exe         图形界面
  solune.exe scan <目录>      命令行扫描并列出重复组
  solune.exe                  不带参数就是用法说明（目前只有 scan）

第一次用请先看 README.md 里的「免责声明」：本程序会把重复图片移进回收站，
回收站不是备份，删之前请先小范围采样确认（SOLUNE_DEMO / --confirm sample）。

数据都落在 %LOCALAPPDATA%\solune\（config.toml、index.db、ops.log、thumbs\），
卸载就是删掉这个目录。旧版 dupfind 的目录会在首次启动时自动搬过来。
"@
[IO.File]::WriteAllText((Join-Path $stage '快速开始.txt'), $readme, (New-Object Text.UTF8Encoding($false)))

if (Test-Path $zip) { Remove-Item -Force $zip }
Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip -CompressionLevel Optimal

Write-Host ''
Write-Host '包内容：'
Get-ChildItem $stage | ForEach-Object {
    '{0,-18} {1,10:N0} 字节' -f $_.Name, $_.Length
}
Write-Host ''
'{0}  {1:N1} MB' -f $zip.Substring($root.Length + 1), ((Get-Item $zip).Length / 1MB)
