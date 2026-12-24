# solishadow 桌面端的 driver 验收。
#
# 用 gpui-kit 的 driver（`GPUI_KIT_DRIVER=stdin`）驱动真实窗口：命令走子进程 stdin，
# 结果是一行一条 JSON，断言按元素 id / 无障碍标签做，不截屏、不动系统指针。
# 窗口靠 SOLISHADOW_QUIET 直接建在屏幕外（不抢焦点）；不能用 show:false 藏起来——
# Windows 没有离屏渲染器，隐藏窗口拿不到有效视口，布局全是 0。
#
# 用法：
#   pwsh tools\accept.ps1
#   pwsh tools\accept.ps1 -NoBuild            # 复用已有 debug 二进制
#   pwsh tools\accept.ps1 -Keep               # 保留临时目录（demo 文件、prefs、索引）
param(
    [string]$Exe = "target\debug\solishadow.exe",
    [switch]$NoBuild,
    [switch]$Keep
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if (-not $NoBuild) {
    Write-Host "== cargo build -p solishadow-app --features driver"
    & cargo build -p solishadow-app --features driver
    if ($LASTEXITCODE -ne 0) { throw "构建失败" }
}
$exePath = if ([IO.Path]::IsPathRooted($Exe)) { $Exe } else { Join-Path $root $Exe }
if (-not (Test-Path -LiteralPath $exePath)) { throw "找不到 $exePath" }

# ── 造数据：3 组重复（每组 2 份）+ 1 个独苗 ─────────────────────────────
# 默认最小文件 64 KiB，所以每组都造在 64 KiB 以上；独苗尺寸唯一，T1 就被淘汰。
$work = Join-Path $env:TEMP ("solishadow-accept-" + [guid]::NewGuid().ToString('N').Substring(0, 8))
$demo = Join-Path $work 'photos'
$local = Join-Path $work 'localappdata'
# 保护区那个目录不放重复文件：它只是给规则栏的保护区标签一条记录，
# 不参与判定，统计断言就仍然是干净的 3 组 / 保留 3。
$prot = Join-Path $work '照片母本'
$null = New-Item -ItemType Directory -Force -Path $demo, $local, $prot

$groups = @(
    @{ dir = 'g1'; size = 128 * 1024 },
    @{ dir = 'g2'; size = 160 * 1024 },
    @{ dir = 'g3'; size = 200 * 1024 }
)
foreach ($g in $groups) {
    $dir = Join-Path $demo $g.dir
    $null = New-Item -ItemType Directory -Force -Path $dir
    foreach ($name in 'a.jpg', 'b.jpg') {
        [IO.File]::WriteAllBytes((Join-Path $dir $name), [byte[]]::new($g.size))
    }
}
[IO.File]::WriteAllBytes((Join-Path $demo 'unique.jpg'), [byte[]]::new(300 * 1024))
$groupCount = $groups.Count
$fileCount = $groupCount * 2

# ── 环境：隔离 LOCALAPPDATA（prefs / 索引 / 缩略图都落在临时目录）──────
$names = @(
    'GPUI_KIT_DRIVER', 'GPUI_KIT_DRIVER_SIZE', 'SOLISHADOW_DEMO', 'SOLISHADOW_QUIET',
    'SOLISHADOW_THEME', 'SOLISHADOW_LANG', 'SOLISHADOW_PROTECT', 'LOCALAPPDATA'
)
$saved = @{}
foreach ($n in $names) { $saved[$n] = [Environment]::GetEnvironmentVariable($n) }

$env:GPUI_KIT_DRIVER = 'stdin'
$env:GPUI_KIT_DRIVER_SIZE = '1200x800'
$env:SOLISHADOW_DEMO = $demo
$env:SOLISHADOW_PROTECT = $prot
$env:SOLISHADOW_QUIET = '1'
$env:SOLISHADOW_THEME = 'dark'
$env:SOLISHADOW_LANG = 'zh'
$env:LOCALAPPDATA = $local

# ── 命令表：一条命令一行，driver 按顺序一条回一行 JSON ──────────────────
$cmd = [System.Collections.Generic.List[string]]::new()
$cmd.Add('windows')                       # 0
$cmd.Add('wait 2500')                     # 1  等扫描跑完（6 个文件，远少于 2.5s）
$cmd.Add('find id:action-bar')            # 2
$cmd.Add('find id:stat-groups')           # 3
$cmd.Add('find id:stat-keep')             # 4
$cmd.Add('find id:stat-delete')           # 5
$cmd.Add('click id:bar-keep-all')         # 6
$cmd.Add('wait 250')                      # 7
$cmd.Add('find id:stat-keep')             # 8
$cmd.Add('find id:stat-delete')           # 9
$cmd.Add('click id:toolbar-undo')         # 10  撤销（工具条）
$cmd.Add('wait 250')                      # 11
$cmd.Add('find id:stat-keep')             # 12
$cmd.Add('find id:protect-tag-0')         # 13  规则栏上的保护区标签（Tag）
$cmd.Add('find id:rm-protect-0')          # 14  标签里的 ×
$cmd.Add('click id:rm-protect-0')         # 15  点 × 取消保护
$cmd.Add('wait 300')                      # 16
$cmd.Add('find id:protect-tag-0')         # 17
$cmd.Add('find id:protect-empty')         # 18  保护区空了，回到「未设置」
$cmd.Add('click role:treeitem label:"扫描设置"')  # 19
$cmd.Add('wait 300')                      # 20
$cmd.Add('find id:page-title')            # 21
# ── 左下角齿轮 → 独立设置页（外观三态 / 语言 / 版本）──────────────────
$cmd.Add('click id:open-settings')        # 22
$cmd.Add('wait 300')                      # 23
$cmd.Add('find id:page-title')            # 24  → 设置
$cmd.Add('find id:pref-theme-auto')       # 25  外观三态都在
$cmd.Add('find id:pref-lang-zh')          # 26  语言两项都在
$cmd.Add('click id:pref-theme-light')     # 27  切浅色（落盘）
$cmd.Add('wait 300')                      # 28
$cmd.Add('click id:pref-lang-en')         # 29  切英文（落盘）
$cmd.Add('wait 300')                      # 30
$cmd.Add('find id:page-title')            # 31  → Settings
# ── 新交互：规则开关 / 快捷键 / 配置过期 / 搜索 ──────────────────────
$cmd.Add('click role:treeitem label:"Duplicates"')  # 32
$cmd.Add('wait 350')                      # 33
$cmd.Add('find id:stat-groups')           # 34
$cmd.Add('click id:rule-1')               # 35  关掉「无副本标记」
$cmd.Add('wait 300')                      # 36
$cmd.Add('find id:stat-keep')             # 37  仍应每组一份
$cmd.Add('click id:rule-1')               # 38  再打开
$cmd.Add('wait 250')                      # 39
$cmd.Add('key j')                         # 40  切到第二组
$cmd.Add('wait 250')                      # 41
$cmd.Add('key 2')                         # 42  选组内第 2 个文件（待删）
$cmd.Add('key x')                         # 43  改为保留
$cmd.Add('wait 300')                      # 44
$cmd.Add('find id:stat-keep')             # 45  → 4
$cmd.Add('key ctrl-z')                    # 46  撤销
$cmd.Add('wait 300')                      # 47
$cmd.Add('find id:stat-keep')             # 48  → 3
$cmd.Add('click role:treeitem label:"Scan settings"') # 49
$cmd.Add('wait 300')                      # 50
$cmd.Add('click id:opt-images-only')      # 51  改配置 → 结果过期
$cmd.Add('wait 300')                      # 52
$cmd.Add('click role:treeitem label:"Duplicates"')  # 53
$cmd.Add('wait 400')                      # 54
$cmd.Add('find id:stale-bar')             # 55  琥珀条出现
$cmd.Add('click id:stale-restore')        # 56  还原配置
$cmd.Add('wait 300')                      # 57
$cmd.Add('find id:stale-bar')             # 58  琥珀条消失
$cmd.Add('click id:filter-input')         # 59
$cmd.Add('type "g1"')                     # 60
$cmd.Add('wait 800')                      # 61  80ms 轮询同步搜索词
$cmd.Add('find id:group-0')               # 62  只剩 g1 那组（组下标 2）
$cmd.Add('find id:group-2')               # 63
# ── v1.1：像素规则 / MFT 直读 / 相似图开关 ────────────────────────────
$cmd.Add('find id:rule-4')                # 64  第 5 条规则「像素更高」
$cmd.Add('click role:treeitem label:"Scan settings"') # 65
$cmd.Add('wait 300')                      # 66
$cmd.Add('find id:opt-mft')               # 67
$cmd.Add('find id:opt-similar')           # 68
$cmd.Add('scroll id:seg-min 0 -380 pixels') # 69  卡片变高后，开关落到了首屏之外：在首屏内的轨道上滚滚轮
$cmd.Add('wait 300')                      # 70
$cmd.Add('click id:opt-similar')          # 71  打开相似图
$cmd.Add('wait 200')                      # 72
$cmd.Add('find id:opt-similar')           # 73
# ── 保护区＝位置行右侧的锁形开关（§5.1）──────────────────────────────
$cmd.Add('click role:treeitem label:"Scan settings"') # 74
$cmd.Add('wait 300')                      # 75
$cmd.Add('scroll id:opt-similar 0 380 pixels') # 76  滚回顶部，锁形开关要在视口里才点得到
$cmd.Add('wait 300')                      # 77
$cmd.Add('find id:loc-lock-0')            # 78  位置行上有锁
$cmd.Add('find id:root-row-0')            # 79  行高基线
$cmd.Add('click id:loc-lock-0')           # 80  点锁开启保护
$cmd.Add('wait 250')                      # 81
$cmd.Add('find id:loc-badge-0')           # 82  「保护中」徽标出现
$cmd.Add('click id:loc-lock-0')           # 83  再点解除
$cmd.Add('wait 250')                      # 84
$cmd.Add('find id:loc-badge-0')           # 85  徽标消失
$cmd.Add('click id:loc-lock-0')           # 86  再开启（落盘）
$cmd.Add('wait 250')                      # 87
$cmd.Add('find id:loc-badge-0')           # 88
$cmd.Add('find id:root-row-0')            # 89  保护态行高不变
$cmd.Add('quit')                          # 90

$psi = [Diagnostics.ProcessStartInfo]::new()
$psi.FileName = $exePath
$psi.WorkingDirectory = $root
$psi.UseShellExecute = $false
$psi.RedirectStandardInput = $true
$psi.RedirectStandardOutput = $true
$psi.RedirectStandardError = $true

$p = $null
$fail = 0
function Check([bool]$ok, [string]$what) {
    if ($ok) {
        Write-Host "  PASS  $what" -ForegroundColor Green
    } else {
        Write-Host "  FAIL  $what" -ForegroundColor Red
        $script:fail++
    }
}
function Field($reply, [string]$path) {
    # 取 JSON 里的值；数字段按数组下标取（PowerShell 的 `$obj.'0'` 不索引数组）。
    $v = $reply
    foreach ($part in $path.Split('.')) {
        if ($null -eq $v) { return $null }
        if ($part -match '^\d+$') {
            $v = $v[[int]$part]
        } else {
            $v = $v.$part
        }
    }
    return $v
}

try {
    Write-Host "== 启动 $exePath"
    $p = [Diagnostics.Process]::Start($psi)
    $p.StandardInput.Write(($cmd -join "`n") + "`n")
    $p.StandardInput.Close()

    # 整段脚本一次写入；读回所有回复（quit 后进程退出，stdout 到 EOF）。
    $read = $p.StandardOutput.ReadToEndAsync()
    if (-not $read.Wait(30000)) {
        $p.Kill()
        throw "driver 30s 内没有退出"
    }
    $stderr = $p.StandardError.ReadToEnd()
    if (-not $p.WaitForExit(5000)) { $p.Kill() }
    $out = $read.Result

    $replies = @(
        $out -split "`r?`n" |
            Where-Object { $_.TrimStart().StartsWith('{') } |
            ForEach-Object { $_ | ConvertFrom-Json }
    )

    Write-Host "== 回复 $($replies.Count) 条 / 命令 $($cmd.Count) 条"
    if ($replies.Count -gt 0) {
        $last = [Math]::Min($replies.Count, $cmd.Count) - 1
        foreach ($i in 0..$last) {
            Write-Host ("  [{0}] {1} -> {2}" -f $i, $cmd[$i], ($replies[$i] | ConvertTo-Json -Compress -Depth 6))
        }
    }
    if ($stderr.Trim()) { Write-Host "== stderr`n$stderr" }

    if ($replies.Count -ne $cmd.Count) {
        Check $false "每条命令一条回复（$($replies.Count)/$($cmd.Count)）"
    } else {
        $bad = @(0..($cmd.Count - 1) | Where-Object { $replies[$_].ok -ne $true })
        Check ($bad.Count -eq 0) "所有命令成功（失败索引：$($bad -join ',')）"

        # 0. 窗口建在屏幕外、拿到有效视口
        $win = @($replies[0].windows)
        Check ($win.Count -eq 1) "只开一个窗口（$($win.Count)）"
        if ($win.Count -eq 1) {
            Check ($win[0].width -gt 0 -and $win[0].height -gt 0) "视口有效（$($win[0].width)x$($win[0].height)）"
        }

        # 2. 执行条 = StatusBar：存在、可见、定高 56、宽度吃满页面列
        $bar = @($replies[2].elements)
        Check ($bar.Count -eq 1) "执行条存在"
        if ($bar.Count -eq 1) {
            Check ([Math]::Abs($bar[0].bounds.height - 56) -lt 0.5) "执行条高 56（实际 $($bar[0].bounds.height)）"
            Check ($bar[0].bounds.width -gt 800) "执行条宽度随页面列（实际 $([Math]::Round($bar[0].bounds.width))）"
            Check ($bar[0].visible -eq $true) "执行条可见"
        }

        # 3-5. 四个统计块：默认每组留一份
        Check ((Field $replies[3] 'elements.0.label') -eq "组 $groupCount") "组数 = $groupCount"
        Check ((Field $replies[4] 'elements.0.label') -eq "保留 $groupCount") "默认保留 $groupCount"
        Check ((Field $replies[5] 'elements.0.label') -eq "待删 $($fileCount - $groupCount)") "默认待删 $($fileCount - $groupCount)"

        # 6-9. 全部保留：统计实时更新
        Check ((Field $replies[6] 'ok') -eq $true) "点击「全部保留」"
        Check ((Field $replies[8] 'elements.0.label') -eq "保留 $fileCount") "全部保留后保留 $fileCount"
        Check ((Field $replies[9] 'elements.0.label') -eq '待删 0') "全部保留后待删 0"

        # 10-12. 撤销回到默认
        Check ((Field $replies[10] 'ok') -eq $true) "点击「撤销」"
        Check ((Field $replies[12] 'elements.0.label') -eq "保留 $groupCount") "撤销后保留 $groupCount"

        # 13-18. 规则栏上的保护区标签 = closable Tag：在、带目录名、点 × 后消失并回到「未设置」
        Check ((Field $replies[13] 'count') -eq 1) "保护区标签（Tag）在规则栏上"
        $tagLabel = [string](Field $replies[13] 'elements.0.label')
        Check ($tagLabel -eq $prot) "标签上就是目录路径（$tagLabel）"
        $tagH = [double](Field $replies[13] 'elements.0.bounds.height')
        Check ($tagH -gt 16 -and $tagH -lt 32) "标签高度是 Tag 的（$tagH）"
        Check ((Field $replies[14] 'count') -eq 1) "标签里有 ×"
        Check ((Field $replies[15] 'ok') -eq $true) "点击标签上的 ×"
        Check ((Field $replies[17] 'count') -eq 0) "点 × 后保护标签消失"
        Check ((Field $replies[18] 'count') -eq 1) "保护区空了显示「未设置」"

        # 19-21. 导航点回设置页
        Check ((Field $replies[19] 'ok') -eq $true) "点击导航「扫描设置」"
        Check ((Field $replies[21] 'elements.0.label') -eq '扫描设置') "页头切到「扫描设置」"

        # 22-24. 左下角齿轮 → 独立设置页
        Check ((Field $replies[22] 'ok') -eq $true) "点击左下角齿轮"
        Check ((Field $replies[24] 'elements.0.label') -eq '设置') "页头切到「设置」"

        # 25-26. 外观三态 + 语言两项都在
        Check ((Field $replies[25] 'count') -eq 1) "外观有「跟随系统」"
        Check ((Field $replies[26] 'count') -eq 1) "语言有「中文」"

        # 27-31. 切浅色 + 切英文：落盘 + 页头跟着变
        $prefsFile = Join-Path $local 'solishadow\config.toml'
        $prefs = if (Test-Path -LiteralPath $prefsFile) { Get-Content -LiteralPath $prefsFile -Raw } else { '' }
        Write-Host "== config.toml`n$prefs"
        Check ($prefs -match '(?m)^theme\s*=\s*"light"$') "选浅色后 config.toml theme=light"
        Check ($prefs -match '(?m)^lang\s*=\s*"en"$') "切英文后 config.toml lang=en"
        Check ((Field $replies[31] 'elements.0.label') -eq 'Settings') "切英文后页头变 Settings"

        # 32-39. 规则链开关：关掉①后仍每组留一份；再打开不影响结果
        Check ((Field $replies[32] 'ok') -eq $true) "切回结果页（英文导航）"
        Check ((Field $replies[34] 'elements.0.label') -eq "Groups $groupCount") "结果页统计仍在（Groups $groupCount）"
        Check ((Field $replies[35] 'ok') -eq $true) "点击规则芯片①"
        Check ((Field $replies[37] 'elements.0.label') -eq "Kept $groupCount") "关掉①后仍每组留一份"

        # 40-48. 快捷键：J 切组、2 选文件、X 改判、Ctrl+Z 撤销
        Check ((Field $replies[40] 'ok') -eq $true) "按 J 切到下一组"
        Check ((Field $replies[45] 'elements.0.label') -eq "Kept $($groupCount + 1)") "X 把待删文件改为保留（Kept $($groupCount + 1)）"
        Check ((Field $replies[48] 'elements.0.label') -eq "Kept $groupCount") "Ctrl+Z 撤销改判（Kept $groupCount）"

        # 49-58. 改配置 → 结果过期 → 还原配置
        Check ((Field $replies[51] 'ok') -eq $true) "关掉「只比对图片」"
        Check ((Field $replies[55] 'count') -eq 1) "配置改动后出现过期提示条"
        Check ((Field $replies[56] 'ok') -eq $true) "点击「还原配置」"
        Check ((Field $replies[58] 'count') -eq 0) "还原后过期提示条消失"

        # 59-63. 搜索：输入 g1 后只剩那一组
        Check ((Field $replies[59] 'ok') -eq $true) "点击搜索框"
        Check ((Field $replies[62] 'count') -eq 0) "搜索后非匹配组被隐藏"
        Check ((Field $replies[63] 'count') -eq 1) "搜索后匹配组仍显示"

        # 64-71. v1.1：规则链第 5 条、NTFS 直读与相似图开关
        Check ((Field $replies[64] 'count') -eq 1) "规则链有第 5 条「像素更高」"
        Check ((Field $replies[64] 'elements.0.label') -match 'Higher resolution') "第 5 条规则标签正确"
        Check ((Field $replies[67] 'count') -eq 1) "设置页有「NTFS 直读枚举」开关"
        Check ((Field $replies[68] 'count') -eq 1) "设置页有「同时找相似图片」开关"
        Check ((Field $replies[71] 'ok') -eq $true) "可以打开相似图开关"
        Check ((Field $replies[73] 'count') -eq 1) "打开后开关仍在（没有触发重扫/崩溃）"

        # 78-89. 保护区锁形开关：在位置行上、可开可关、保护态行高不变、落盘到 config.toml
        Check ((Field $replies[78] 'count') -eq 1) "位置行上有锁形开关"
        $rowH = [double](Field $replies[79] 'elements.0.bounds.height')
        Check ((Field $replies[82] 'count') -eq 1) "点锁后出现「保护中」徽标"
        Check ((Field $replies[85] 'count') -eq 0) "再点一次解除保护（徽标消失）"
        Check ((Field $replies[88] 'count') -eq 1) "第三次点锁又开启保护"
        $rowH2 = [double](Field $replies[89] 'elements.0.bounds.height')
        Check ([Math]::Abs($rowH2 - $rowH) -lt 0.5) "保护态位置行行高不变（$rowH）"
        $cfg2 = Get-Content -LiteralPath $prefsFile -Raw
        Check ($cfg2 -match '(?m)^\[protected\]' -and $cfg2.Contains($demo)) "锁形开关把位置写进 config.toml 的 [protected] dirs"

        Check ($p.ExitCode -eq 0) "进程正常退出（code $($p.ExitCode)）"
    }
}
finally {
    if ($p -and -not $p.HasExited) { $p.Kill() }
    foreach ($n in $names) {
        if ($null -eq $saved[$n]) {
            Remove-Item "Env:$n" -ErrorAction SilentlyContinue
        } else {
            Set-Item "Env:$n" $saved[$n]
        }
    }
    if (-not $Keep) {
        Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
    } else {
        Write-Host "== 保留临时目录 $work"
    }
}

Write-Host ""
if ($fail -eq 0) {
    Write-Host "PASS  driver 验收全部通过" -ForegroundColor Green
    exit 0
} else {
    Write-Host "FAIL  $fail 项未通过" -ForegroundColor Red
    exit 1
}
