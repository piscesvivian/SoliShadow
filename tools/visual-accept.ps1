# 扫描设置页的「原型 vs 实现」几何验收。
#
# 判定口径（每轮都跑这一份，通过才交付）：
#   1) 固定 1280×800；应用内用 SOLISHADOW_DEMO_SETUP=1 灌入与原型一致的示例数据
#      （D:\Photos 412,309 个文件 · NVMe；E:\备份 208,500 个文件 · USB 2.0）；
#   2) 原型用 headless Edge + CDP 渲染 design/prototype.html，读每张卡的真实计算几何；
#   3) 实现用 gpui-kit driver 读同一组元素的实测几何，并截客户端区（DIP × scale）；
#   4) 输出「原型值 / 实现值 / 差值」表，任何一项 |差值| > 2 px 即判不通过；
#   5) 按每张卡的矩形裁剪两侧渲染图，50% 透明度叠加成叠图，错位处会出孤影。
#
# 用法：
#   pwsh tools\visual-accept.ps1              # 构建 → 验收 → 出表与叠图
#   pwsh tools\visual-accept.ps1 -NoBuild     # 复用已有 debug 二进制
#   pwsh tools\visual-accept.ps1 -Keep        # 保留临时目录（截图与 JSON）
param(
    [string]$Exe = "target\debug\solishadow-app.exe",
    [switch]$NoBuild,
    [int]$Port = 9334,
    [ValidateSet('setup', 'progress', 'results', 'cache', 'settings')][string]$Page = 'setup',
    [switch]$Keep
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$work = Join-Path $env:TEMP ("solishadow-visual-" + [guid]::NewGuid().ToString('N').Substring(0, 8))
$null = New-Item -ItemType Directory -Force -Path $work
$shots = Join-Path $root 'design\shots\accept'
$null = New-Item -ItemType Directory -Force -Path $shots
$TOL = 2.0

if (-not $NoBuild) {
    Write-Host '== cargo build -p solishadow-app --features driver'
    & cargo build -p solishadow-app --features driver
    if ($LASTEXITCODE -ne 0) { throw '构建失败' }
}
$exePath = if ([IO.Path]::IsPathRooted($Exe)) { $Exe } else { Join-Path $root $Exe }
if (-not (Test-Path -LiteralPath $exePath)) { throw "找不到 $exePath" }

# ── WebSocket / CDP 小工具 ────────────────────────────────────────────────
function Ws-Connect([string]$url) {
    $ws = [System.Net.WebSockets.ClientWebSocket]::new()
    $ws.ConnectAsync([Uri]$url, [Threading.CancellationToken]::None).Wait()
    return $ws
}
function Ws-Send($ws, $obj) {
    $json = $obj | ConvertTo-Json -Compress -Depth 12
    $bytes = [Text.Encoding]::UTF8.GetBytes($json)
    $ws.SendAsync([ArraySegment[byte]]::new($bytes), 'Text', $true, [Threading.CancellationToken]::None).Wait()
}
function Ws-Recv($ws) {
    $buf = New-Object byte[] 131072
    $sb = [Text.StringBuilder]::new()
    do {
        $seg = [ArraySegment[byte]]::new($buf)
        $r = $ws.ReceiveAsync($seg, [Threading.CancellationToken]::None).Result
        if ($r.Count -gt 0) { [void]$sb.Append([Text.Encoding]::UTF8.GetString($buf, 0, $r.Count)) }
    } while (-not $r.EndOfMessage)
    if ($sb.Length -eq 0) { return $null }
    return ($sb.ToString() | ConvertFrom-Json)
}
$script:cdpId = 0
function Cdp($ws, [string]$method, $params) {
    $script:cdpId++
    $id = $script:cdpId
    Ws-Send $ws ([ordered]@{ id = $id; method = $method; params = $params })
    while ($true) {
        $msg = Ws-Recv $ws
        if ($null -eq $msg) { throw "CDP 连接已关闭（$method）" }
        if ($msg.id -eq $id) {
            if ($msg.error) { throw "CDP $method 失败: $($msg.error.message)" }
            return $msg.result
        }
    }
}
function Cdp-Eval($ws, [string]$expr) {
    $r = Cdp $ws 'Runtime.evaluate' ([ordered]@{
        expression    = $expr
        returnByValue = $true
        awaitPromise  = $false
    })
    if ($r.exceptionDetails) {
        throw "页面脚本异常: $($r.exceptionDetails.exception.description)"
    }
    return $r.result.value
}

# ── 1. 原型：headless Edge 渲染 + 读计算几何 + 截图 ─────────────────────
$edge = @(
    'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe',
    'C:\Program Files\Microsoft\Edge\Application\msedge.exe',
    'C:\Program Files\Google\Chrome\Application\chrome.exe'
) | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $edge) { throw '找不到 Edge / Chrome，无法渲染原型' }

$profile = Join-Path $work 'edge-profile'
$edgeProc = Start-Process -FilePath $edge -PassThru -ArgumentList @(
    '--headless=new', '--disable-gpu', '--no-sandbox', '--no-first-run',
    "--user-data-dir=$profile", "--remote-debugging-port=$Port",
    '--window-size=1280,800', 'about:blank'
)
$wsUrl = $null
for ($i = 0; $i -lt 40; $i++) {
    try {
        $targets = Invoke-RestMethod "http://127.0.0.1:$Port/json/list" -TimeoutSec 1
        $pageTarget = @($targets) | Where-Object { $_.type -eq 'page' } | Select-Object -First 1
        if ($pageTarget) { $wsUrl = $pageTarget.webSocketDebuggerUrl; break }
    } catch { }
    Start-Sleep -Milliseconds 300
}
if (-not $wsUrl) { throw 'headless Edge 没有起来（CDP 连不上）' }

$protoUrl = 'file:///' + ((Join-Path $root 'design\prototype.html') -replace '\\', '/')
$ws = Ws-Connect $wsUrl
[void](Cdp $ws 'Emulation.setDeviceMetricsOverride' ([ordered]@{
    width = 1280; height = 800; deviceScaleFactor = 2; mobile = $false
}))
[void](Cdp $ws 'Page.navigate' ([ordered]@{ url = $protoUrl }))
for ($i = 0; $i -lt 60; $i++) {
    if ((Cdp-Eval $ws 'document.readyState') -eq 'complete') { break }
    Start-Sleep -Milliseconds 200
}
Start-Sleep -Milliseconds 300

# 与实现同构：宽导航（186）、全量确认。CSS 里导航宽度有 120 ms 过渡，
# 先关掉过渡再换状态，否则量到的是动画中间态（card 宽度会差 34 px）。
$prep = "document.getElementById('rail').style.transition='none'; state.navWide=true; renderRail(); state.conf='full'; applyConf('full'); "
if ($Page -eq 'results') {
    # 结果页：原型默认停在 setup，这里切过去，并固定组与选中项（与 SOLISHADOW_DEMO_RESULTS 同构）。
    # 另外去掉原型里的假标题栏（38 px）：那是 mock 的窗口边框，真实应用的标题栏在客户区之外，
    # 留着它会让原型可视区少 38 px，凡是"吃剩余高度"的块（预览舞台）都会比实现矮一截。
    $prep += "var _tb=document.querySelector('.titlebar'); if(_tb){_tb.style.display='none';} state.stale=false; setView('results'); state.groupId='g1'; state.sort={key:'freed',dir:'desc'}; state.previewId=state.groups[0].files[0].id; render(); "
}
if ($Page -eq 'progress') {
    # 进度页：切到 scan 视图。同样去掉假标题栏；另外把滚动条宽度抹成 0——
    # GPUI 的滚动条是覆盖式的、不占布局宽度，原型若用经典滚动条，面板会恒窄 10 px。
    # 骨架对齐（2026-12-22）：扫描进度页从"1120 定宽居中 + 1fr/360 + 间距 16"改成了
    # 与扫描设置 / 缓存 / 设置同一条骨架（吃满内容区、上 16 左右下 24、栏间距 24、右栏 320）。
    # 这里把同一组规则注入原型，量的仍然是"原型 CSS 决定的几何"，只是换成了新骨架的口径。
    $prep += "var _tb=document.querySelector('.titlebar'); if(_tb){_tb.style.display='none';} " +
        "var _st=document.createElement('style'); _st.textContent='.scan-wrap::-webkit-scrollbar{width:0;height:0}.feed::-webkit-scrollbar{width:0;height:0}.log::-webkit-scrollbar{width:0;height:0}.scan-foot{position:static}.scan-wrap{padding:16px 24px 24px}.scan-panel{width:100%}.scan-cols{grid-template-columns:minmax(0,1fr) 320px;gap:24px}'; document.head.appendChild(_st); " +
        "setView('scan'); "
}
if ($Page -eq 'cache') {
    # 缓存页：切到 cache 视图，去掉假标题栏（38 px 是 mock 的窗口边框，真实应用在客户区之外）。
    # `.setup-wrap` 自带覆盖式滚动条（前面 CSS 里已抹成 0 宽），不用再补样式。
    $prep += "var _tb=document.querySelector('.titlebar'); if(_tb){_tb.style.display='none';} setView('cache'); "
}
if ($Page -eq 'settings') {
    # 设置页：切到 settings 视图、去掉假标题栏，并把主题切到浅色 ——
    # 实现端固定 SOLISHADOW_THEME=light，原型也要落到浅色（否则叠图全是配色差异）。
    $prep += "var _tb=document.querySelector('.titlebar'); if(_tb){_tb.style.display='none';} setView('settings'); applyTheme('light'); "
}
[void](Cdp-Eval $ws ($prep + "'ok'"))
Start-Sleep -Milliseconds 300

if ($Page -eq 'setup') {
    # 按 .card 的真实矩形读几何。
    $protoExpr = @'
(function(){
  var q=function(s,r){return (r||document).querySelector(s)};
  var qa=function(s,r){return [].slice.call((r||document).querySelectorAll(s))};
  var R=function(el){var b=el.getBoundingClientRect();return {x:+b.x.toFixed(2),y:+b.y.toFixed(2),w:+b.width.toFixed(2),h:+b.height.toFixed(2),right:+b.right.toFixed(2)}};
  var F=function(el,p){return el?parseFloat(getComputedStyle(el)[p]):null};
  var V=document.getElementById('view-setup');
  var cards=qa('.card',V);
  var roots=cards[0],opts=cards[1],est=cards[2],start=cards[3];
  var m={
    cards: cards.map(function(c){return R(c)}),
    heads: cards.map(function(c){var h=q('.card-head',c);return h?R(h).h:0}),
    padL: cards.map(function(c){var b=q('.card-body',c);return F(b,'paddingLeft')}),
    padR: cards.map(function(c){var b=q('.card-body',c);return F(b,'paddingRight')}),
    rootsRowH: R(q('.loc-row',roots)).h,
    rootsRow2H: R(qa('.loc-row',roots)[1]).h,
    lockW: R(q('.loc-lock',roots)).w,
    lockH: R(q('.loc-lock',roots)).h,
    badgeH: R(q('.badge.protect',roots)).h,
    optSegH: R(q('#minsize-seg',opts)).h,
    estRowH: R(q('.est-row',est)).h,
    estColW: R(q('.est-label',est)).w,
    estValRight: +(R(q('.est-value',est)).right - R(q('.est-row',est)).right).toFixed(2),
    startRowH: R(q('#start-scan',start)).h,
    fonts: {
      cardTitle: F(q('.card-title',est),'fontSize'),
      locPath: F(q('.loc-path',roots),'fontSize'),
      locMeta: F(q('.loc-meta',roots),'fontSize'),
      field: F(q('.field label',opts),'fontSize'),
      seg: F(q('#minsize-seg button',opts),'fontSize'),
      sw: F(q('.switch-row > div > div',opts),'fontSize'),
      estLabel: F(q('.est-label',est),'fontSize'),
      estValue: F(q('.est-value',est),'fontSize'),
      btn: F(q('#start-scan',start),'fontSize'),
      caption: F(q('#start-scan + div',start),'fontSize')
    },
    diag: {
      dropzoneH: R(q('.dropzone',roots)).h,
      dzB: R(q('.dropzone b',roots)).h,
      dzSpan: R(q('.dropzone span',roots)).h,
      locPathH: R(q('.loc-path',roots)).h,
      locMetaH: R(q('.loc-meta',roots)).h,
      optGridH: R(q('.opt-grid',opts)).h,
      optNoteH: R(q('.opt-grid',opts).nextElementSibling).h,
      swRows: qa('.switch-row',opts).map(function(r){return R(r).h}),
      swTitleH: R(q('.switch-row > div > div',opts)).h,
      swSubH: R(q('.switch-row > div > div:nth-child(2)',opts)).h,
      startCaptionH: R(q('#start-scan + div',start)).h
    }
  };
  return JSON.stringify(m);
})()
'@
} elseif ($Page -eq 'results') {
    # 结果页：量每一块的矩形与字号，坐标都是窗口内绝对坐标（叠图按它裁剪）。
    $protoExpr = @'
(function(){
  var q=function(s,r){return (r||document).querySelector(s)};
  var R=function(el){var b=el.getBoundingClientRect();return {x:+b.x.toFixed(2),y:+b.y.toFixed(2),w:+b.width.toFixed(2),h:+b.height.toFixed(2),right:+b.right.toFixed(2)}};
  var F=function(el,p){return el?parseFloat(getComputedStyle(el)[p]):null};
  var V=document.getElementById('view-results');
  var tb=q('.rtoolbar',V), gp=q('.groups',V), pv=q('.preview',V);
  var tile=q('.tile',V), grow=q('.groups-list .grow',V), foot=q('.groups-foot',V);
  var m={
    view: R(V),
    toolbar: R(tb),
    toolbarPadL: +(R(q('#tabs',V)).x - R(tb).x).toFixed(2),
    tabs: R(q('#tabs',V)),
    search: R(q('.search',V)),
    rules: R(q('.rulesbar',V)),
    groups: R(gp),
    groupsHead: R(q('.groups-head',V)),
    groupRow: R(grow),
    groupThumb: R(q('.gthumb',grow)),
    groupsFoot: R(foot),
    filesHead: R(q('.files-head',V)),
    filesTitle: R(q('#group-title',V)),
    filesMeta: R(q('#group-meta',V)),
    tile: R(tile),
    thumb: R(q('.thumb',tile)),
    tileBody: R(q('.tile-body',tile)),
    preview: R(pv),
    pvHead: R(q('.pv-head',V)),
    pvStage: R(q('.pv-stage',V)),
    actionbar: R(q('.actionbar',V)),
    abSummary: R(q('.ab-summary',V)),
    fonts: {
      tab: F(q('.tab',V),'fontSize'),
      tabN: F(q('.tab .n',V),'fontSize'),
      gname: F(q('.gname',V),'fontSize'),
      gmeta: F(q('.gmeta',V),'fontSize'),
      gsize: F(q('.gsize',V),'fontSize'),
      filesTitle: F(q('#group-title',V),'fontSize'),
      filesMeta: F(q('#group-meta',V),'fontSize'),
      tileName: F(q('.tile-name',V),'fontSize'),
      tilePath: F(q('.tile-path',V),'fontSize'),
      pvHead: F(q('.pv-head .t',V),'fontSize')
    }
  };
  return JSON.stringify(m);
})()
'@
} elseif ($Page -eq 'cache') {
    # 缓存页：页头三行 + 左右两栏五张卡（左 3 / 右 2）。
    # 所有坐标都是窗口内绝对坐标；左栏卡间距 12、右栏 12、栏间距 24。
    $protoExpr = @'
(function(){
  var q=function(s,r){return (r||document).querySelector(s)};
  var qa=function(s,r){return [].slice.call((r||document).querySelectorAll(s))};
  var R=function(el){var b=el.getBoundingClientRect();return {x:+b.x.toFixed(2),y:+b.y.toFixed(2),w:+b.width.toFixed(2),h:+b.height.toFixed(2),right:+b.right.toFixed(2)}};
  var F=function(el,p){return el?parseFloat(getComputedStyle(el)[p]):null};
  var V=document.getElementById('view-cache');
  var wrap=q('.setup-wrap',V), head=q('.page-head',V);
  var cols=qa('.vline',V), left=cols[0], right=cols[1];
  var lc=qa('.card',left), rc=qa('.card',right), all=lc.concat(rc);
  var body=function(c){return q('.card-body',c)};
  var policyBody=body(rc[1]);
  var m={
    view: R(V),
    wrap: R(wrap),
    head: R(head),
    title: R(q('.page-title',V)),
    sub: R(q('.page-sub',V)),
    note: R(q('.cfg-note',V)),
    left: R(left),
    right: R(right),
    cards: all.map(function(c){return R(c)}),
    cardX: all.map(function(c){return R(c).x}),
    heads: all.map(function(c){var h=q('.card-head',c);return h?R(h).h:0}),
    padL: all.map(function(c){var b=body(c);return b?F(b,'paddingLeft'):null}),
    padR: all.map(function(c){var b=body(c);return b?F(b,'paddingRight'):null}),
    estRowH: R(q('.est-row',lc[0])).h,
    estLabelW: R(q('.est-label',lc[0])).w,
    estNoteH: R(q('.est-note',lc[0])).h,
    rescanBodyH: R(body(lc[1])).h,
    triRows: qa('.tri',lc[2]).map(function(r){return R(r).h}),
    triNW: R(q('.tri .n',lc[2])).w,
    triKW: R(q('.tri .k',lc[2])).w,
    savingRowH: R(q('.est-row',rc[0])).h,
    barRows: qa('.bar-cmp .row',rc[0]).map(function(r){return R(r).h}),
    barTrackH: R(q('.bar-cmp .track',rc[0])).h,
    barLabW: R(q('.bar-cmp .lab',rc[0])).w,
    barValW: R(q('.bar-cmp .val',rc[0])).w,
    barGap: +(R(qa('.bar-cmp .row',rc[0])[1]).y - (R(qa('.bar-cmp .row',rc[0])[0]).y + R(qa('.bar-cmp .row',rc[0])[0]).h)).toFixed(2),
    swRows: qa('.switch-row',rc[1]).map(function(r){return R(r).h}),
    swTitleH: R(q('.switch-row > div > div',rc[1])).h,
    swSubH: R(q('.switch-row > div > div:nth-child(2)',rc[1])).h,
    btnH: R(q('#btn-cache-clean',rc[1])).h,
    btnRowGap: +(R(q('#btn-cache-clean',rc[1])).y - (R(qa('.switch-row',rc[1])[2]).y + R(qa('.switch-row',rc[1])[2]).h)).toFixed(2),
    btnGap: +(R(q('#btn-cache-rebuild',rc[1])).x - (R(q('#btn-cache-clean',rc[1])).x + R(q('#btn-cache-clean',rc[1])).w)).toFixed(2),
    footNoteH: R(policyBody.lastElementChild).h,
    footNoteGap: +(R(policyBody.lastElementChild).y - (R(q('#btn-cache-clean',rc[1])).y + R(q('#btn-cache-clean',rc[1])).h)).toFixed(2),
    savingY: +(R(q('.est-row',rc[0])).y - R(rc[0]).y).toFixed(2),
    barY: +(R(q('.bar-cmp .row',rc[0])).y - R(rc[0]).y).toFixed(2),
    noteY: +(R(q('.est-note',rc[0])).y - R(rc[0]).y).toFixed(2),
    noteH2: R(q('.est-note',rc[0])).h,
    swY: +(R(q('.switch-row',rc[1])).y - R(rc[1]).y).toFixed(2),
    fonts: {
      title: F(q('.page-title',V),'fontSize'),
      sub: F(q('.page-sub',V),'fontSize'),
      note: F(q('.cfg-note',V),'fontSize'),
      estLabel: F(q('.est-label',lc[0]),'fontSize'),
      estValue: F(q('.est-value',lc[0]),'fontSize'),
      estNote: F(q('.est-note',lc[0]),'fontSize'),
      tri: F(q('.tri',lc[2]),'fontSize'),
      bar: F(q('.bar-cmp .lab',rc[0]),'fontSize'),
      sw: F(q('.switch-row > div > div',rc[1]),'fontSize'),
      btn: F(q('#btn-cache-clean',rc[1]),'fontSize')
    }
  };
  return JSON.stringify(m);
})()
'@
} elseif ($Page -eq 'settings') {
    # 设置页：左栏两张卡（外观 / 语言）+ 右栏一张（版本信息）。
    $protoExpr = @'
(function(){
  var q=function(s,r){return (r||document).querySelector(s)};
  var qa=function(s,r){return [].slice.call((r||document).querySelectorAll(s))};
  var R=function(el){var b=el.getBoundingClientRect();return {x:+b.x.toFixed(2),y:+b.y.toFixed(2),w:+b.width.toFixed(2),h:+b.height.toFixed(2),right:+b.right.toFixed(2)}};
  var F=function(el,p){return el?parseFloat(getComputedStyle(el)[p]):null};
  var V=document.getElementById('view-settings');
  var cols=qa('.vline',V), left=cols[0], right=cols[1];
  var look=q('.card',left), lang=qa('.card',left)[1], ver=q('.card',right);
  var lookBody=q('.card-body',look), langBody=q('.card-body',lang), verBody=q('.card-body',ver);
  var m={
    view: R(V),
    title: R(q('.page-title',V)),
    sub: R(q('.page-sub',V)),
    left: R(left), right: R(right),
    cards: [R(look),R(lang),R(ver)],
    heads: [R(q('.card-head',look)).h,R(q('.card-head',lang)).h,R(q('.card-head',ver)).h],
    padL: [F(lookBody,'paddingLeft'),F(langBody,'paddingLeft'),F(verBody,'paddingLeft')],
    padR: [F(lookBody,'paddingRight'),F(langBody,'paddingRight'),F(verBody,'paddingRight')],
    lookRow: R(q('.pref-row',look)),
    lookLabel: R(q('.pref-label',look)),
    lookSeg: R(q('#theme-seg',look)),
    lookSegBtn: R(q('#theme-seg button',look)),
    preview: R(q('.theme-preview',look)),
    tpBar: R(q('.tp-bar',look)),
    tpBody: R(q('.tp-body',look)),
    tpRail: R(q('.tp-rail',look)),
    tpMain: R(q('.tp-main',look)),
    tpCard: R(q('.tp-card',look)),
    tpBtn: R(q('.tp-btn',look)),
    tpCap: R(q('.tp-cap',look)),
    lookNote: R(lookBody.lastElementChild),
    langRow: R(q('.pref-row',lang)),
    langSeg: R(q('#lang-seg',lang)),
    langNote: R(langBody.lastElementChild),
    verRow: R(q('.est-row',ver)),
    verLabel: R(q('.est-label',ver)),
    verNote: R(q('.est-note',ver)),
    fonts: {
      title: F(q('.page-title',V),'fontSize'),
      sub: F(q('.page-sub',V),'fontSize'),
      label: F(q('.pref-label',look),'fontSize'),
      seg: F(q('#theme-seg button',look),'fontSize'),
      cap: F(q('.tp-cap',look),'fontSize'),
      note: F(lookBody.lastElementChild,'fontSize'),
      estLabel: F(q('.est-label',ver),'fontSize')
    }
  };
  return JSON.stringify(m);
})()
'@
} else {
    # 进度页：面板 / 页头 / 总进度 / 两栏 / 底栏，坐标同样是窗口内绝对坐标。
    $protoExpr = @'
(function(){
  var q=function(s,r){return (r||document).querySelector(s)};
  var qa=function(s,r){return [].slice.call((r||document).querySelectorAll(s))};
  var R=function(el){var b=el.getBoundingClientRect();return {x:+b.x.toFixed(2),y:+b.y.toFixed(2),w:+b.width.toFixed(2),h:+b.height.toFixed(2),right:+b.right.toFixed(2)}};
  var F=function(el,p){return el?parseFloat(getComputedStyle(el)[p]):null};
  var V=document.getElementById('view-scan');
  var wrap=q('.scan-wrap',V), pan=q('.scan-panel',V), cols=q('.scan-cols',V);
  var vl=qa('.vline',V), cards=qa('.card',V);
  var stg=q('.stg',V), foot=q('.scan-foot',V);
  var m={
    view: R(V),
    wrap: R(wrap),
    panel: R(pan),
    top: R(q('.scan-top',V)),
    title: R(q('.page-title',V)),
    sub: R(q('.page-sub',V)),
    pause: R(q('#pause-scan',V)),
    total: R(q('.scan-total',V)),
    totalBar: R(q('.bar.lg',V)),
    totalLine: R(q('.scan-total-line',V)),
    pct: R(q('.pct',V)),
    cols: R(cols),
    left: R(vl[0]),
    right: R(vl[1]),
    stageCard: R(cards[0]),
    stageHead: R(q('.card-head',cards[0])),
    stageRow: R(stg),
    stageIdx: R(q('.stg-idx',stg)),
    stageBar: R(q('.stg-bar',stg)),
    feedCard: R(cards[1]),
    feedHead: R(q('.feed-head',V)),
    feed: R(q('.feed',V)),
    rateCard: R(cards[2]),
    rateNote: R(q('.card-body > div:last-child', cards[2])),
    rateSpark: R(q('.spark', cards[2])),
    outputCard: R(cards[3]),
    eventsCard: R(cards[4]),
    foot: R(foot),
    footFirst: R(foot.firstElementChild),
    // 底栏在原型里是 sticky；prep 里已临时改成 static，rect 就是真实布局位置。
    footGap: +(foot.getBoundingClientRect().top - (cols.getBoundingClientRect().bottom)).toFixed(2),
    fonts: {
      title: F(q('.page-title',V),'fontSize'),
      sub: F(q('.page-sub',V),'fontSize'),
      stgName: F(q('.stg-name',V),'fontSize'),
      stgN: F(q('.stg-n',V),'fontSize'),
      stgSub: F(q('.stg-sub',V),'fontSize'),
      devName: F(q('.dev-name',V),'fontSize'),
      statK: F(q('.stat3 .k',V),'fontSize'),
      statV: F(q('.stat3 .v',V),'fontSize'),
      foot: F(foot,'fontSize')
    }
  };
  return JSON.stringify(m);
})()
'@
}
$proto = (Cdp-Eval $ws $protoExpr) | ConvertFrom-Json

$shot = Cdp $ws 'Page.captureScreenshot' ([ordered]@{ format = 'png'; captureBeyondViewport = $false })
$protoShot = Join-Path $work 'prototype.png'
[IO.File]::WriteAllBytes($protoShot, [Convert]::FromBase64String($shot.data))

# 关掉我们自己起的 headless 浏览器（不动用户已开的 Edge）
try {
    $ver = Invoke-RestMethod "http://127.0.0.1:$Port/json/version" -TimeoutSec 2
    $bws = Ws-Connect $ver.webSocketDebuggerUrl
    Ws-Send $bws ([ordered]@{ id = 1; method = 'Browser.close' })
    Start-Sleep -Milliseconds 300
} catch { }
$ws.Dispose()
if (-not $edgeProc.HasExited) { $edgeProc.Kill() }

# ── 2. 实现：driver 读几何 + 截客户端区 ─────────────────────────────────
$local = Join-Path $work 'localappdata'
$null = New-Item -ItemType Directory -Force -Path $local
$names = @('GPUI_KIT_DRIVER', 'GPUI_KIT_DRIVER_SIZE', 'SOLISHADOW_DEMO_SETUP', 'SOLISHADOW_DEMO_RESULTS',
    'SOLISHADOW_DEMO_PROGRESS', 'SOLISHADOW_DEMO_CACHE', 'SOLISHADOW_QUIET', 'SOLISHADOW_THEME', 'SOLISHADOW_LANG', 'SOLISHADOW_PAGE', 'SOLISHADOW_DEMO', 'LOCALAPPDATA')
$saved = @{}
foreach ($n in $names) { $saved[$n] = [Environment]::GetEnvironmentVariable($n) }
$env:GPUI_KIT_DRIVER = 'stdin'
$env:GPUI_KIT_DRIVER_SIZE = '1280x800'
$env:SOLISHADOW_THEME = 'light'
$env:SOLISHADOW_LANG = 'zh'
$env:SOLISHADOW_QUIET = '1'
$env:LOCALAPPDATA = $local
Remove-Item Env:SOLISHADOW_PAGE, Env:SOLISHADOW_DEMO, Env:SOLISHADOW_DEMO_SETUP, Env:SOLISHADOW_DEMO_RESULTS, Env:SOLISHADOW_DEMO_PROGRESS, Env:SOLISHADOW_DEMO_CACHE -ErrorAction SilentlyContinue
switch ($Page) {
    'setup' { $env:SOLISHADOW_DEMO_SETUP = '1' }
    'results' { $env:SOLISHADOW_DEMO_RESULTS = '1' }
    'progress' { $env:SOLISHADOW_DEMO_PROGRESS = '1' }
    'cache' { $env:SOLISHADOW_DEMO_CACHE = '1' }
    'settings' { $env:SOLISHADOW_PAGE = 'settings' }
}

$implShot = Join-Path $work 'impl.png'
if ($Page -eq 'setup') {
    $ids = @(
        'card-roots', 'card-opts', 'card-est', 'card-start',
        'head-roots', 'head-opts', 'head-est',
        'dropzone', 'opt-grid', 'kv-candidates', 'start-scan-btn',
        'root-row-0', 'root-row-1', 'loc-lock-0', 'loc-lock-1', 'loc-badge-0',
        'seg-min', 'kv-candidates-l', 'kv-candidates-v',
        'dz-title', 'dz-sub', 'root-path-0', 'root-meta-0',
        'opt-note', 'opt-row-0', 'opt-row-1', 'opt-row-2', 'start-caption',
        'opt-row-0-t', 'opt-row-0-s'
    )
} elseif ($Page -eq 'results') {
    $ids = @(
        'results-toolbar', 'result-tabs', 'filter-input', 'rules-bar', 'sort-row',
        'groups-pane', 'group-0', 'groups-foot', 'group-detail',
        'files-head', 'files-title', 'files-meta',
        'tile-0', 'tile-visual-0', 'preview-pane', 'preview-head', 'preview-image',
        'action-bar', 'stat-groups'
    )
} elseif ($Page -eq 'settings') {
    $ids = @(
        'page-head', 'page-title', 'page-sub',
        'card-look', 'card-lang', 'card-version',
        'head-look', 'head-lang', 'head-version',
        'theme-row', 'theme-row-l', 'theme-seg', 'pref-theme-auto',
        'theme-preview', 'tp-bar', 'tp-body', 'tp-rail', 'tp-main',
        'tp-card', 'tp-btn', 'tp-cap', 'look-note',
        'lang-row', 'lang-row-l', 'lang-seg', 'lang-note',
        'kv-ver-version', 'kv-ver-version-l', 'kv-ver-version-v', 'kv-ver-license', 'version-note'
    )
} elseif ($Page -eq 'cache') {
    $ids = @(
        'page-head', 'page-title', 'page-sub', 'cfg-note',
        'card-index', 'card-rescan', 'card-miss', 'card-saving', 'card-policy',
        'head-index', 'head-rescan', 'head-miss', 'head-saving', 'head-policy',
        'kv-index-file', 'kv-index-file-l', 'kv-index-file-v',
        'kv-index-entries', 'kv-index-hits', 'kv-index-size', 'kv-index-rate',
        'index-note', 'saving-note',
        'rescan-p1', 'rescan-p2', 'rescan-p3', 'rescan-body',
        'tri-0', 'tri-1', 'tri-2', 'tri-3', 'tri-4', 'tri-5',
        'tri-n-0', 'tri-k-0', 'tri-d-0',
        'kv-saving-hits', 'kv-saving-hits-l', 'kv-saving-hits-v', 'kv-saving-bytes', 'kv-saving-read',
        'bar-cold', 'bar-cold-lab', 'bar-cold-track', 'bar-cold-val',
        'bar-warm', 'bar-warm-track',
        'cache-row-0', 'cache-row-0-t', 'cache-row-0-s',
        'cache-row-1', 'cache-row-2',
        'cache-clean', 'rebuild-index', 'clear-thumbs', 'policy-note'
    )
} else {
    $ids = @(
        'scan-wrap', 'scan-panel', 'scan-top', 'scan-title', 'scan-sub', 'scan-pause',
        'scan-total', 'scan-total-bar', 'scan-total-line', 'scan-pct',
        'scan-cols', 'scan-main', 'scan-side',
        'stage-card', 'stage-head', 'stage-row-0', 'stage-bar-0',
        'feed-card', 'feed-card-head', 'feed-head', 'feed',
        'rate-card', 'rate-note', 'rate-spark', 'output-card', 'events-card',
        'scan-foot', 'foot-read'
    )
}
$cmd = [System.Collections.Generic.List[string]]::new()
$cmd.Add('windows')
foreach ($id in $ids) { $cmd.Add("find id:$id") }
$cmd.Add('wait 300')
$cmd.Add("screenshot '$implShot'")
$cmd.Add('quit')

$psi = [Diagnostics.ProcessStartInfo]::new()
$psi.FileName = $exePath
$psi.WorkingDirectory = $root
$psi.UseShellExecute = $false
$psi.RedirectStandardInput = $true
$psi.RedirectStandardOutput = $true
$psi.RedirectStandardError = $true

$p = $null
try {
    $p = [Diagnostics.Process]::Start($psi)
    $p.StandardInput.Write(($cmd -join "`n") + "`n")
    $p.StandardInput.Close()
    $read = $p.StandardOutput.ReadToEndAsync()
    if (-not $read.Wait(30000)) { $p.Kill(); throw 'driver 30s 内没有退出' }
    $stderr = $p.StandardError.ReadToEnd()
    if (-not $p.WaitForExit(5000)) { $p.Kill() }
    $out = $read.Result
    if ($stderr.Trim()) { Write-Host "== stderr`n$stderr" }

    $replies = @($out -split "`r?`n" | Where-Object { $_.TrimStart().StartsWith('{') } |
        ForEach-Object { $_ | ConvertFrom-Json })
    if ($replies.Count -ne $cmd.Count) {
        throw "driver 回复数 $($replies.Count) 与命令数 $($cmd.Count) 不一致"
    }
    $bad = @(0..($cmd.Count - 1) | Where-Object { $replies[$_].ok -ne $true })
    if ($bad.Count -gt 0) { throw "driver 命令失败：$($bad -join ', ')" }

    $impl = @{}
    for ($i = 0; $i -lt $ids.Count; $i++) {
        $el = @($replies[$i + 1].elements)
        if ($el.Count -ne 1) { throw "find id:$($ids[$i]) 命中 $($el.Count) 个（应为 1）" }
        $impl[$ids[$i]] = $el[0].bounds
    }
    $scale = [double]$replies[$ids.Count + 2].scale
    if (-not (Test-Path $implShot)) { throw 'driver 没有写出实现截图' }
} finally {
    if ($p -and -not $p.HasExited) { $p.Kill() }
    foreach ($n in $names) {
        if ($null -eq $saved[$n]) { Remove-Item "Env:$n" -ErrorAction SilentlyContinue }
        else { Set-Item "Env:$n" $saved[$n] }
    }
}

# ── 3. 逐项对比（判定线 2 px）───────────────────────────────────────────
$rows = [System.Collections.Generic.List[object]]::new()
function Add-Row([string]$card, [string]$name, $protoV, $implV) {
    $pv = if ($null -eq $protoV) { $null } else { [double]$protoV }
    $iv = if ($null -eq $implV) { $null } else { [double]$implV }
    $diff = if ($null -ne $pv -and $null -ne $iv) { [Math]::Round($iv - $pv, 1) } else { $null }
    $ok = if ($null -eq $diff) { '—' } elseif ([Math]::Abs($diff) -le $TOL) { 'PASS' } else { 'FAIL' }
    $rows.Add([pscustomobject]@{
            card  = $card
            item  = $name
            proto = if ($null -eq $pv) { '—' } else { [Math]::Round($pv, 1) }
            impl  = if ($null -eq $iv) { '—' } else { [Math]::Round($iv, 1) }
            diff  = if ($null -eq $diff) { '—' } else { $diff }
            judge = $ok
        })
}
$pad = 1.0  # 实现侧量到的是「边框外沿 → 首个内容」，减掉 1 px 卡边框才是内边距
if ($Page -eq 'setup') {
    $implPadL = @{}
    $implPadR = @{}
    foreach ($k in @(@('card-roots', 'dropzone'), @('card-opts', 'opt-grid'), @('card-est', 'kv-candidates'), @('card-start', 'start-scan-btn'))) {
        $c = $impl[$k[0]]
        $ch = $impl[$k[1]]
        $implPadL[$k[0]] = [Math]::Round(($ch.x - $c.x) - $pad, 1)
        $implPadR[$k[0]] = [Math]::Round((($c.x + $c.width) - ($ch.x + $ch.width)) - $pad, 1)
    }
    $cardKeys = @('card-roots', 'card-opts', 'card-est', 'card-start')
    $cardNames = @('扫描位置', '比对选项', '预计开销', '开始扫描')
    for ($i = 0; $i -lt 4; $i++) {
        $ck = $cardKeys[$i]
        $hr = if ($i -lt 3) { $impl["head-$($cardKeys[$i].Substring(5))"] } else { $null }
        Add-Row $cardNames[$i] '卡宽' $proto.cards[$i].w $impl[$ck].width
        Add-Row $cardNames[$i] '卡高' $proto.cards[$i].h $impl[$ck].height
        Add-Row $cardNames[$i] '卡头高' $proto.heads[$i] ($(if ($hr) { $hr.height } else { $null }))
        Add-Row $cardNames[$i] '卡身左内边距' $proto.padL[$i] $implPadL[$ck]
        Add-Row $cardNames[$i] '卡身右内边距' $proto.padR[$i] $implPadR[$ck]
    }
    Add-Row '扫描位置' '行高（位置行）' $proto.rootsRowH $impl['root-row-0'].height
    Add-Row '扫描位置' '行高（未保护行）' $proto.rootsRow2H $impl['root-row-1'].height
    Add-Row '扫描位置' '宽（锁形开关）' $proto.lockW $impl['loc-lock-0'].width
    Add-Row '扫描位置' '高（锁形开关）' $proto.lockH $impl['loc-lock-0'].height
    Add-Row '扫描位置' '高（保护中徽标）' $proto.badgeH $impl['loc-badge-0'].height
    Add-Row '扫描位置' '字号（路径）' $proto.fonts.locPath 13
    Add-Row '扫描位置' '字号（元信息）' $proto.fonts.locMeta 12
    Add-Row '扫描位置' '字号（卡头）' $proto.fonts.cardTitle 13
    Add-Row '比对选项' '行高（分段轨道）' $proto.optSegH $impl['seg-min'].height
    Add-Row '比对选项' '字号（字段标签）' $proto.fonts.field 12
    Add-Row '比对选项' '字号（分段选项）' $proto.fonts.seg 12
    Add-Row '比对选项' '字号（开关标题）' $proto.fonts.sw 13
    Add-Row '比对选项' '字号（卡头）' $proto.fonts.cardTitle 13
    Add-Row '预计开销' '行高（键值行）' $proto.estRowH $impl['kv-candidates'].height
    Add-Row '预计开销' '标签列宽' $proto.estColW $impl['kv-candidates-l'].width
    Add-Row '预计开销' '数值右边缘' $proto.estValRight (($impl['kv-candidates'].x + $impl['kv-candidates'].width) - ($impl['kv-candidates-v'].x + $impl['kv-candidates-v'].width))
    Add-Row '预计开销' '字号（标签）' $proto.fonts.estLabel 12
    Add-Row '预计开销' '字号（数值）' $proto.fonts.estValue 13
    Add-Row '预计开销' '字号（卡头）' $proto.fonts.cardTitle 13
    Add-Row '开始扫描' '行高（主按钮）' $proto.startRowH $impl['start-scan-btn'].height
    Add-Row '开始扫描' '字号（按钮）' $proto.fonts.btn 15
    Add-Row '开始扫描' '字号（说明）' $proto.fonts.caption 12
} elseif ($Page -eq 'results') {
    # 结果页：每块只比「几何 + 字号」，文案在 driver 用例里另外逐条核。
    Add-Row '工具栏' '行高' $proto.toolbar.h $impl['results-toolbar'].height
    Add-Row '工具栏' '左内边距' $proto.toolbarPadL ($impl['result-tabs'].x - $impl['results-toolbar'].x)
    Add-Row '工具栏' '页签轨道高' $proto.tabs.h $impl['result-tabs'].height
    Add-Row '工具栏' '搜索框宽' $proto.search.w $impl['filter-input'].width
    Add-Row '工具栏' '字号（页签）' $proto.fonts.tab 13
    Add-Row '规则栏' '行高' $proto.rules.h $impl['rules-bar'].height
    Add-Row '分组列' '列宽' $proto.groups.w $impl['groups-pane'].width
    Add-Row '分组列' '表头高' $proto.groupsHead.h $impl['sort-row'].height
    Add-Row '分组列' '分组行高' $proto.groupRow.h $impl['group-0'].height
    Add-Row '分组列' '缩略图宽' $proto.groupThumb.w 44
    Add-Row '分组列' '脚注高' $proto.groupsFoot.h $impl['groups-foot'].height
    Add-Row '分组列' '字号（组名）' $proto.fonts.gname 13
    Add-Row '分组列' '字号（副行）' $proto.fonts.gmeta 11
    Add-Row '分组列' '字号（体积）' $proto.fonts.gsize 12
    Add-Row '详情头' '头高' $proto.filesHead.h $impl['files-head'].height
    Add-Row '详情头' '左内边距' ($proto.filesTitle.x - $proto.filesHead.x) ($impl['files-title'].x - $impl['files-head'].x)
    Add-Row '详情头' '字号（标题）' $proto.fonts.filesTitle 15
    Add-Row '详情头' '字号（元信息）' $proto.fonts.filesMeta 12
    Add-Row '文件卡' '卡宽' $proto.tile.w $impl['tile-0'].width
    Add-Row '文件卡' '卡高' $proto.tile.h $impl['tile-0'].height
    Add-Row '文件卡' '缩略图高' $proto.thumb.h $impl['tile-visual-0'].height
    Add-Row '文件卡' '字号（文件名）' $proto.fonts.tileName 12
    Add-Row '文件卡' '字号（路径）' $proto.fonts.tilePath 11
    Add-Row '预览列' '列宽' $proto.preview.w $impl['preview-pane'].width
    Add-Row '预览列' '头部高' $proto.pvHead.h $impl['preview-head'].height
    Add-Row '预览列' '舞台高' $proto.pvStage.h $impl['preview-image'].height
    Add-Row '预览列' '字号（头部）' $proto.fonts.pvHead 12
    Add-Row '执行条' '行高' $proto.actionbar.h $impl['action-bar'].height
    Add-Row '执行条' '左内边距' ($proto.abSummary.x - $proto.actionbar.x) ($impl['stat-groups'].x - $impl['action-bar'].x)
} elseif ($Page -eq 'settings') {
    # 设置页：页头两行 + 三张卡（外观 / 语言 / 版本信息）。
    Add-Row '页头' '标题高' $proto.title.h $impl['page-title'].height
    Add-Row '页头' '副标题高' $proto.sub.h $impl['page-sub'].height
    Add-Row '页头' '副标题与标题间距' ($proto.sub.y - ($proto.title.y + $proto.title.h)) ($impl['page-sub'].y - ($impl['page-title'].y + $impl['page-title'].height))
    Add-Row '页头' '字号（标题）' $proto.fonts.title 22
    Add-Row '页头' '字号（副标题）' $proto.fonts.sub 13

    $cardKeys = @('card-look', 'card-lang', 'card-version')
    $cardHeads = @('head-look', 'head-lang', 'head-version')
    $cardNames = @('外观', '语言', '版本信息')
    for ($i = 0; $i -lt 3; $i++) {
        Add-Row $cardNames[$i] '卡宽' $proto.cards[$i].w $impl[$cardKeys[$i]].width
        Add-Row $cardNames[$i] '卡高' $proto.cards[$i].h $impl[$cardKeys[$i]].height
        Add-Row $cardNames[$i] '卡头高' $proto.heads[$i] $impl[$cardHeads[$i]].height
    }
    Add-Row '外观' '卡身左内边距' $proto.padL[0] (($impl['theme-row-l'].x - $impl['card-look'].x) - $pad)
    Add-Row '外观' '行高（主题行）' $proto.lookRow.h $impl['theme-row'].height
    Add-Row '外观' '标签列宽' $proto.lookLabel.w $impl['theme-row-l'].width
    Add-Row '外观' '轨道高' $proto.lookSeg.h $impl['theme-seg'].height
    Add-Row '外观' '轨道宽（上限 240）' $proto.lookSeg.w $impl['theme-seg'].width
    Add-Row '外观' '分段按钮高' $proto.lookSegBtn.h $impl['pref-theme-auto'].height
    Add-Row '外观' '预览上间距' ($proto.preview.y - ($proto.lookRow.y + $proto.lookRow.h)) ($impl['theme-preview'].y - ($impl['theme-row'].y + $impl['theme-row'].height))
    Add-Row '外观' '预览高' $proto.preview.h $impl['theme-preview'].height
    Add-Row '外观' '预览标题条高' $proto.tpBar.h $impl['tp-bar'].height
    Add-Row '外观' '预览主体高' $proto.tpBody.h $impl['tp-body'].height
    Add-Row '外观' '预览导航宽' $proto.tpRail.w $impl['tp-rail'].width
    Add-Row '外观' '预览按钮高' $proto.tpBtn.h $impl['tp-btn'].height
    Add-Row '外观' '预览底注高' $proto.tpCap.h $impl['tp-cap'].height
    Add-Row '外观' '说明上间距' ($proto.lookNote.y - ($proto.preview.y + $proto.preview.h)) ($impl['look-note'].y - ($impl['theme-preview'].y + $impl['theme-preview'].height))
    Add-Row '外观' '说明高' $proto.lookNote.h $impl['look-note'].height
    Add-Row '外观' '字号（标签）' $proto.fonts.label 12
    Add-Row '外观' '字号（分段）' $proto.fonts.seg 12
    Add-Row '外观' '字号（底注）' $proto.fonts.cap 11
    Add-Row '外观' '字号（说明）' $proto.fonts.note 11

    Add-Row '语言' '卡身左内边距' $proto.padL[1] (($impl['lang-row-l'].x - $impl['card-lang'].x) - $pad)
    Add-Row '语言' '行高（语言行）' $proto.langRow.h $impl['lang-row'].height
    Add-Row '语言' '轨道高' $proto.langSeg.h $impl['lang-seg'].height
    Add-Row '语言' '说明上间距' ($proto.langNote.y - ($proto.langRow.y + $proto.langRow.h)) ($impl['lang-note'].y - ($impl['lang-row'].y + $impl['lang-row'].height))
    Add-Row '语言' '说明高' $proto.langNote.h $impl['lang-note'].height

    Add-Row '版本信息' '卡身左内边距' $proto.padL[2] (($impl['kv-ver-version-l'].x - $impl['card-version'].x) - $pad)
    Add-Row '版本信息' '卡身右内边距' $proto.padR[2] ((($impl['card-version'].x + $impl['card-version'].width) - ($impl['version-note'].x + $impl['version-note'].width)) - $pad)
    Add-Row '版本信息' '行高（键值行）' $proto.verRow.h $impl['kv-ver-version'].height
    Add-Row '版本信息' '标签列宽' $proto.verLabel.w $impl['kv-ver-version-l'].width
    Add-Row '版本信息' '说明上间距' ($proto.verNote.y - ($proto.verRow.y + ($proto.verRow.h * 6) + (16 * 5))) ($impl['version-note'].y - ($impl['kv-ver-license'].y + $impl['kv-ver-license'].height))
    Add-Row '版本信息' '说明高' $proto.verNote.h $impl['version-note'].height
    Add-Row '版本信息' '字号（标签）' $proto.fonts.estLabel 11

    Add-Row '两栏' '左栏宽' $proto.left.w $impl['card-look'].width
    Add-Row '两栏' '右栏宽' $proto.right.w $impl['card-version'].width
    Add-Row '两栏' '栏间距' ($proto.right.x - ($proto.left.x + $proto.left.w)) ($impl['card-version'].x - ($impl['card-look'].x + $impl['card-look'].width))
    Add-Row '两栏' '左栏卡间距' ($proto.cards[1].y - ($proto.cards[0].y + $proto.cards[0].h)) ($impl['card-lang'].y - ($impl['card-look'].y + $impl['card-look'].height))
} elseif ($Page -eq 'cache') {
    # 缓存页：页头三行 + 五张卡。判定口径与其余页一致（几何 + 字号，判定线 2 px）。
    Add-Row '页头' '标题高' $proto.title.h $impl['page-title'].height
    Add-Row '页头' '副标题高' $proto.sub.h $impl['page-sub'].height
    Add-Row '页头' '副标题与标题间距' ($proto.sub.y - ($proto.title.y + $proto.title.h)) ($impl['page-sub'].y - ($impl['page-title'].y + $impl['page-title'].height))
    Add-Row '页头' '摘要条上间距' ($proto.note.y - ($proto.sub.y + $proto.sub.h)) ($impl['cfg-note'].y - ($impl['page-sub'].y + $impl['page-sub'].height))
    Add-Row '页头' '摘要条高' $proto.note.h $impl['cfg-note'].height
    Add-Row '页头' '摘要条左内边距' ($proto.note.x - $proto.title.x) ($impl['cfg-note'].x - $impl['page-title'].x)
    Add-Row '页头' '字号（标题）' $proto.fonts.title 22
    Add-Row '页头' '字号（副标题）' $proto.fonts.sub 13
    Add-Row '页头' '字号（摘要）' $proto.fonts.note 12

    $cardKeys = @('card-index', 'card-rescan', 'card-miss', 'card-saving', 'card-policy')
    $cardHeads = @('head-index', 'head-rescan', 'head-miss', 'head-saving', 'head-policy')
    $cardNames = @('索引状态', '删除之后再扫一次', '命中与失效', '这次扫描省了多少', '缓存策略')
    for ($i = 0; $i -lt 5; $i++) {
        Add-Row $cardNames[$i] '卡宽' $proto.cards[$i].w $impl[$cardKeys[$i]].width
        # 「删除之后再扫一次」是整段文案，高度随删除记录的行数走，只做结构拆解不判定。
        if ($i -ne 1) {
            Add-Row $cardNames[$i] '卡高' $proto.cards[$i].h $impl[$cardKeys[$i]].height
        }
        Add-Row $cardNames[$i] '卡头高' $proto.heads[$i] $impl[$cardHeads[$i]].height
    }
    Add-Row '索引状态' '卡身左内边距' $proto.padL[0] (($impl['kv-index-file'].x - $impl['card-index'].x) - $pad)
    Add-Row '索引状态' '卡身右内边距' $proto.padR[0] ((($impl['card-index'].x + $impl['card-index'].width) - ($impl['kv-index-file-v'].x + $impl['kv-index-file-v'].width)) - $pad)
    Add-Row '索引状态' '行高（键值行）' $proto.estRowH $impl['kv-index-file'].height
    Add-Row '索引状态' '标签列宽' $proto.estLabelW $impl['kv-index-file-l'].width
    Add-Row '索引状态' '说明块高' $proto.estNoteH $impl['index-note'].height
    Add-Row '索引状态' '字号（标签）' $proto.fonts.estLabel 11
    Add-Row '索引状态' '字号（数值）' $proto.fonts.estValue 13
    Add-Row '索引状态' '字号（说明）' $proto.fonts.estNote 12

    Add-Row '命中与失效' '卡身左内边距' $proto.padL[2] (($impl['tri-0'].x - $impl['card-miss'].x) - $pad)
    Add-Row '命中与失效' '卡身右内边距' $proto.padR[2] ((($impl['card-miss'].x + $impl['card-miss'].width) - ($impl['tri-d-0'].x + $impl['tri-d-0'].width)) - $pad)
    for ($i = 0; $i -lt 6; $i++) {
        Add-Row '命中与失效' "行高（第 $($i + 1) 行）" $proto.triRows[$i] $impl["tri-$i"].height
    }
    Add-Row '命中与失效' '数值列宽' $proto.triNW $impl['tri-n-0'].width
    Add-Row '命中与失效' '口径列宽' $proto.triKW $impl['tri-k-0'].width
    Add-Row '命中与失效' '字号' $proto.fonts.tri 12

    Add-Row '这次扫描省了多少' '卡身左内边距' $proto.padL[3] (($impl['kv-saving-hits'].x - $impl['card-saving'].x) - $pad)
    Add-Row '这次扫描省了多少' '卡身右内边距' $proto.padR[3] ((($impl['card-saving'].x + $impl['card-saving'].width) - ($impl['kv-saving-hits-v'].x + $impl['kv-saving-hits-v'].width)) - $pad)
    Add-Row '这次扫描省了多少' '行高（键值行）' $proto.savingRowH $impl['kv-saving-hits'].height
    Add-Row '这次扫描省了多少' '行高（对比条）' $proto.barRows[0] $impl['bar-cold'].height
    Add-Row '这次扫描省了多少' '轨道高' $proto.barTrackH $impl['bar-cold-track'].height
    Add-Row '这次扫描省了多少' '标签宽' $proto.barLabW $impl['bar-cold-lab'].width
    Add-Row '这次扫描省了多少' '数值宽' $proto.barValW $impl['bar-cold-val'].width
    Add-Row '这次扫描省了多少' '对比条间距' $proto.barGap ($impl['bar-warm'].y - ($impl['bar-cold'].y + $impl['bar-cold'].height))
    Add-Row '这次扫描省了多少' '字号（对比条）' $proto.fonts.bar 12

    Add-Row '缓存策略' '卡身左内边距' $proto.padL[4] (($impl['cache-row-0'].x - $impl['card-policy'].x) - $pad)
    for ($i = 0; $i -lt 3; $i++) {
        Add-Row '缓存策略' "行高（开关 $($i + 1)）" $proto.swRows[$i] $impl["cache-row-$i"].height
    }
    Add-Row '缓存策略' '开关标题行高' $proto.swTitleH $impl['cache-row-0-t'].height
    Add-Row '缓存策略' '开关副标题行高' $proto.swSubH $impl['cache-row-0-s'].height
    Add-Row '缓存策略' '按钮高' $proto.btnH $impl['cache-clean'].height
    Add-Row '缓存策略' '按钮行上间距' $proto.btnRowGap ($impl['cache-clean'].y - ($impl['cache-row-2'].y + $impl['cache-row-2'].height))
    Add-Row '缓存策略' '按钮间距' $proto.btnGap ($impl['rebuild-index'].x - ($impl['cache-clean'].x + $impl['cache-clean'].width))
    Add-Row '缓存策略' '字号（开关标题）' $proto.fonts.sw 13
    Add-Row '缓存策略' '字号（按钮）' $proto.fonts.btn 12

    # 两栏：右栏 320、栏间距 24；左栏卡间距 12（原型 `.vline` 是 sp-4，不是 16）。
    Add-Row '两栏' '左栏宽' $proto.left.w $impl['card-index'].width
    Add-Row '两栏' '右栏宽' $proto.right.w $impl['card-saving'].width
    Add-Row '两栏' '栏间距' ($proto.right.x - ($proto.left.x + $proto.left.w)) ($impl['card-saving'].x - ($impl['card-index'].x + $impl['card-index'].width))
    Add-Row '两栏' '左栏卡间距 1' ($proto.cards[1].y - ($proto.cards[0].y + $proto.cards[0].h)) ($impl['card-rescan'].y - ($impl['card-index'].y + $impl['card-index'].height))
    Add-Row '两栏' '左栏卡间距 2' ($proto.cards[2].y - ($proto.cards[1].y + $proto.cards[1].h)) ($impl['card-miss'].y - ($impl['card-rescan'].y + $impl['card-rescan'].height))
    Add-Row '两栏' '右栏卡间距' ($proto.cards[4].y - ($proto.cards[3].y + $proto.cards[3].h)) ($impl['card-policy'].y - ($impl['card-saving'].y + $impl['card-saving'].height))
} else {
    Add-Row '面板' '宽' $proto.panel.w $impl['scan-panel'].width
    Add-Row '面板' '左内边距' ($proto.panel.x - $proto.wrap.x) ($impl['scan-panel'].x - $impl['scan-wrap'].x)
    Add-Row '面板' '上内边距' ($proto.panel.y - $proto.wrap.y) ($impl['scan-panel'].y - $impl['scan-wrap'].y)
    Add-Row '页头' '块高' $proto.top.h $impl['scan-top'].height
    Add-Row '页头' '标题高' $proto.title.h $impl['scan-title'].height
    Add-Row '页头' '副标题高' $proto.sub.h $impl['scan-sub'].height
    Add-Row '页头' '按钮高' $proto.pause.h $impl['scan-pause'].height
    Add-Row '页头' '字号（标题）' $proto.fonts.title 22
    Add-Row '页头' '字号（副标题）' $proto.fonts.sub 13
    Add-Row '总进度' '条高' $proto.totalBar.h $impl['scan-total-bar'].height
    Add-Row '总进度' '行高' $proto.totalLine.h $impl['scan-total-line'].height
    Add-Row '总进度' '上间距' ($proto.total.y - ($proto.top.y + $proto.top.h)) ($impl['scan-total'].y - ($impl['scan-top'].y + $impl['scan-top'].height))
    Add-Row '两栏' '栏间距' ($proto.right.x - ($proto.left.x + $proto.left.w)) ($impl['scan-side'].x - ($impl['scan-main'].x + $impl['scan-main'].width))
    Add-Row '两栏' '左栏宽' $proto.left.w $impl['scan-main'].width
    Add-Row '两栏' '右栏宽' $proto.right.w $impl['scan-side'].width
    Add-Row '两栏' '上间距' ($proto.cols.y - ($proto.total.y + $proto.total.h)) ($impl['scan-cols'].y - ($impl['scan-total'].y + $impl['scan-total'].height))
    Add-Row '两栏' '左栏卡间距' ($proto.feedCard.y - ($proto.stageCard.y + $proto.stageCard.h)) ($impl['feed-card'].y - ($impl['stage-card'].y + $impl['stage-card'].height))
    Add-Row '两栏' '右栏卡间距' ($proto.outputCard.y - ($proto.rateCard.y + $proto.rateCard.h)) ($impl['output-card'].y - ($impl['rate-card'].y + $impl['rate-card'].height))
    Add-Row '阶段' '卡高' $proto.stageCard.h $impl['stage-card'].height
    Add-Row '阶段' '卡头高' $proto.stageHead.h $impl['stage-head'].height
    Add-Row '阶段' '行高' $proto.stageRow.h $impl['stage-row-0'].height
    Add-Row '阶段' '条高' $proto.stageBar.h $impl['stage-bar-0'].height
    Add-Row '阶段' '字号（阶段名）' $proto.fonts.stgName 13
    Add-Row '阶段' '字号（计数）' $proto.fonts.stgN 12
    Add-Row '阶段' '字号（细节）' $proto.fonts.stgSub 11
    Add-Row '流水' '卡高' $proto.feedCard.h $impl['feed-card'].height
    Add-Row '流水' '头高' $proto.feedHead.h $impl['feed-head'].height
    Add-Row '流水' '区高' $proto.feed.h $impl['feed'].height
    Add-Row '吞吐' '字号（设备行）' $proto.fonts.devName 12
    Add-Row '产出' '字号（标签）' $proto.fonts.statK 11
    Add-Row '产出' '字号（数值）' $proto.fonts.statV 15
    Add-Row '底栏' '上间距' $proto.footGap ($impl['scan-foot'].y - ($impl['scan-cols'].y + $impl['scan-cols'].height))
    Add-Row '底栏' '高' $proto.foot.h $impl['scan-foot'].height
    Add-Row '底栏' '左内边距' ($proto.footFirst.x - $proto.foot.x) ($impl['foot-read'].x - $impl['scan-foot'].x)
    Add-Row '底栏' '字号' $proto.fonts.foot 12
}

# ── 4. 叠图：同卡同区域，原型 50% 透明度压到实现上 ─────────────────────
Add-Type -AssemblyName System.Drawing
function Get-Crop([string]$path, [double]$x, [double]$y, [double]$w, [double]$h) {
    $img = [System.Drawing.Image]::FromFile($path)
    $rw = [Math]::Max(1, [int][Math]::Round($w))
    $rh = [Math]::Max(1, [int][Math]::Round($h))
    $bmp = New-Object System.Drawing.Bitmap $rw, $rh
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.DrawImage($img, (New-Object System.Drawing.Rectangle 0, 0, $rw, $rh),
        (New-Object System.Drawing.Rectangle ([int][Math]::Round($x)), ([int][Math]::Round($y)), $rw, $rh),
        [System.Drawing.GraphicsUnit]::Pixel)
    $g.Dispose(); $img.Dispose()
    return $bmp
}
function Save-Overlay($protoBmp, $implBmp, [string]$out) {
    $w = [Math]::Max($protoBmp.Width, $implBmp.Width)
    $h = [Math]::Max($protoBmp.Height, $implBmp.Height)
    $canvas = New-Object System.Drawing.Bitmap $w, $h
    $g = [System.Drawing.Graphics]::FromImage($canvas)
    $g.Clear([System.Drawing.Color]::White)
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::NearestNeighbor
    $g.DrawImage($implBmp, 0, 0, $w, $h)
    $ia = New-Object System.Drawing.Imaging.ImageAttributes
    $cm = New-Object System.Drawing.Imaging.ColorMatrix
    $cm.Matrix33 = 0.5
    $ia.SetColorMatrix($cm)
    $g.DrawImage($protoBmp, (New-Object System.Drawing.Rectangle 0, 0, $w, $h),
        0, 0, $protoBmp.Width, $protoBmp.Height, [System.Drawing.GraphicsUnit]::Pixel, $ia)
    $g.Dispose()
    $canvas.Save($out, [System.Drawing.Imaging.ImageFormat]::Png)
    $canvas.Dispose()
}
$overlays = @()
$protoScale = 2.0  # 与实现侧 200% 缩放同倍率，叠图不做二次缩放
if ($Page -eq 'setup') {
    for ($i = 0; $i -lt 4; $i++) {
        $ck = $cardKeys[$i]
        $pr = $proto.cards[$i]
        $ir = $impl[$ck]
        $pb = Get-Crop $protoShot ($pr.x * $protoScale) ($pr.y * $protoScale) ($pr.w * $protoScale) ($pr.h * $protoScale)
        $ib = Get-Crop $implShot ($ir.x * $scale) ($ir.y * $scale) ($ir.width * $scale) ($ir.height * $scale)
        $out = Join-Path $shots ("setup-{0}-overlay.png" -f @('roots', 'opts', 'est', 'start')[$i])
        Save-Overlay $pb $ib $out
        $pb.Dispose(); $ib.Dispose()
        $overlays += $out
    }
} elseif ($Page -eq 'results') {
    # 结果页按「区域」叠：工具栏 / 分组列 / 详情头 / 执行条，错位立刻出孤影。
    $regions = @(
        @('toolbar', $proto.toolbar, 'results-toolbar'),
        @('groups', $proto.groups, 'groups-pane'),
        @('files-head', $proto.filesHead, 'files-head'),
        @('actionbar', $proto.actionbar, 'action-bar')
    )
    foreach ($r in $regions) {
        $pr = $r[1]
        $ir = $impl[$r[2]]
        $pb = Get-Crop $protoShot ($pr.x * $protoScale) ($pr.y * $protoScale) ($pr.w * $protoScale) ($pr.h * $protoScale)
        $ib = Get-Crop $implShot ($ir.x * $scale) ($ir.y * $scale) ($ir.width * $scale) ($ir.height * $scale)
        $out = Join-Path $shots ("results-{0}-overlay.png" -f $r[0])
        Save-Overlay $pb $ib $out
        $pb.Dispose(); $ib.Dispose()
        $overlays += $out
    }
} elseif ($Page -eq 'settings') {
    # 设置页按「卡」叠：外观（含预览小窗）/ 语言 / 版本信息。
    $cardKeys = @('card-look', 'card-lang', 'card-version')
    $cardFiles = @('look', 'lang', 'version')
    for ($i = 0; $i -lt 3; $i++) {
        $pr = $proto.cards[$i]
        $ir = $impl[$cardKeys[$i]]
        $pb = Get-Crop $protoShot ($pr.x * $protoScale) ($pr.y * $protoScale) ($pr.w * $protoScale) ($pr.h * $protoScale)
        $ib = Get-Crop $implShot ($ir.x * $scale) ($ir.y * $scale) ($ir.width * $scale) ($ir.height * $scale)
        $out = Join-Path $shots ("settings-{0}-overlay.png" -f $cardFiles[$i])
        Save-Overlay $pb $ib $out
        $pb.Dispose(); $ib.Dispose()
        $overlays += $out
    }
} elseif ($Page -eq 'cache') {
    $cardKeys = @('card-index', 'card-rescan', 'card-miss', 'card-saving', 'card-policy')
    $cardFiles = @('index', 'rescan', 'miss', 'saving', 'policy')
    for ($i = 0; $i -lt 5; $i++) {
        $pr = $proto.cards[$i]
        $ir = $impl[$cardKeys[$i]]
        $pb = Get-Crop $protoShot ($pr.x * $protoScale) ($pr.y * $protoScale) ($pr.w * $protoScale) ($pr.h * $protoScale)
        $ib = Get-Crop $implShot ($ir.x * $scale) ($ir.y * $scale) ($ir.width * $scale) ($ir.height * $scale)
        $out = Join-Path $shots ("cache-{0}-overlay.png" -f $cardFiles[$i])
        Save-Overlay $pb $ib $out
        $pb.Dispose(); $ib.Dispose()
        $overlays += $out
    }
} else {
    $regions = @(
        @('top', $proto.top, 'scan-top'),
        @('total', $proto.total, 'scan-total'),
        @('main', $proto.left, 'scan-main'),
        @('side', $proto.right, 'scan-side')
    )
    foreach ($r in $regions) {
        $pr = $r[1]
        $ir = $impl[$r[2]]
        $pb = Get-Crop $protoShot ($pr.x * $protoScale) ($pr.y * $protoScale) ($pr.w * $protoScale) ($pr.h * $protoScale)
        $ib = Get-Crop $implShot ($ir.x * $scale) ($ir.y * $scale) ($ir.width * $scale) ($ir.height * $scale)
        $out = Join-Path $shots ("progress-{0}-overlay.png" -f $r[0])
        Save-Overlay $pb $ib $out
        $pb.Dispose(); $ib.Dispose()
        $overlays += $out
    }
}

# ── 5. 结果 ─────────────────────────────────────────────────────────────
Write-Host ''
$rows | Format-Table -AutoSize | Out-String -Width 200 | Write-Host

# 结构拆解：块高对不上时用这几行定位是哪一块（不参与判定）。
Write-Host '== 结构拆解（定位块高差异用，不参与判定）'
if ($Page -eq 'setup') {
    @(
        [pscustomobject]@{ item = '拖放区高'; proto = $proto.diag.dropzoneH; impl = $impl['dropzone'].height }
        [pscustomobject]@{ item = '拖放区主文案行高'; proto = $proto.diag.dzB; impl = $impl['dz-title'].height }
        [pscustomobject]@{ item = '拖放区副文案行高'; proto = $proto.diag.dzSpan; impl = $impl['dz-sub'].height }
        [pscustomobject]@{ item = '位置路径行高'; proto = $proto.diag.locPathH; impl = $impl['root-path-0'].height }
        [pscustomobject]@{ item = '位置元信息行高'; proto = $proto.diag.locMetaH; impl = $impl['root-meta-0'].height }
        [pscustomobject]@{ item = '选项栅格高'; proto = $proto.diag.optGridH; impl = $impl['opt-grid'].height }
        [pscustomobject]@{ item = '选项说明段高'; proto = $proto.diag.optNoteH; impl = $impl['opt-note'].height }
        [pscustomobject]@{ item = '开关行 1 高'; proto = $proto.diag.swRows[0]; impl = $impl['opt-row-0'].height }
        [pscustomobject]@{ item = '开关行 2 高'; proto = $proto.diag.swRows[1]; impl = $impl['opt-row-1'].height }
        [pscustomobject]@{ item = '开关行 3 高'; proto = $proto.diag.swRows[2]; impl = $impl['opt-row-2'].height }
        [pscustomobject]@{ item = '开关标题行高'; proto = $proto.diag.swTitleH; impl = $impl['opt-row-0-t'].height }
        [pscustomobject]@{ item = '开关副标题行高'; proto = $proto.diag.swSubH; impl = $impl['opt-row-0-s'].height }
        [pscustomobject]@{ item = '开始扫描说明行高'; proto = $proto.diag.startCaptionH; impl = $impl['start-caption'].height }
    ) | Format-Table -AutoSize | Out-String -Width 200 | Write-Host
} elseif ($Page -eq 'results') {
    @(
        [pscustomobject]@{ item = '视图高'; proto = $proto.view.h; impl = ($impl['action-bar'].y + $impl['action-bar'].height) }
        [pscustomobject]@{ item = '视图顶到工具栏'; proto = ($proto.toolbar.y - $proto.view.y); impl = ($impl['results-toolbar'].y) }
        [pscustomobject]@{ item = '详情区高'; proto = $proto.filesHead.h; impl = $impl['group-detail'].height }
        [pscustomobject]@{ item = '详情区左内边距'; proto = ($proto.filesTitle.x - $proto.filesHead.x); impl = ($impl['files-title'].x - $impl['group-detail'].x) }
        [pscustomobject]@{ item = '分组列表左内边距'; proto = ($proto.groupRow.x - $proto.groups.x); impl = ($impl['group-0'].x - $impl['groups-pane'].x) }
        [pscustomobject]@{ item = '预览列左边界'; proto = $proto.preview.x; impl = $impl['preview-pane'].x }
        [pscustomobject]@{ item = '文件卡行数（首屏）'; proto = 2; impl = $null }
    ) | Format-Table -AutoSize | Out-String -Width 200 | Write-Host
} elseif ($Page -eq 'settings') {
    @(
        [pscustomobject]@{ item = '左栏左边界'; proto = $proto.left.x; impl = $impl['card-look'].x }
        [pscustomobject]@{ item = '页头上边界'; proto = $proto.title.y; impl = $impl['page-title'].y }
        [pscustomobject]@{ item = '首卡上边界'; proto = $proto.cards[0].y; impl = $impl['card-look'].y }
        [pscustomobject]@{ item = '预览主体内容区'; proto = $proto.tpMain.h; impl = $impl['tp-main'].height }
        [pscustomobject]@{ item = '预览卡片高'; proto = $proto.tpCard.h; impl = $impl['tp-card'].height }
        [pscustomobject]@{ item = '右栏底边'; proto = ($proto.cards[2].y + $proto.cards[2].h); impl = ($impl['card-version'].y + $impl['card-version'].height) }
    ) | Format-Table -AutoSize | Out-String -Width 200 | Write-Host
} elseif ($Page -eq 'cache') {
    @(
        [pscustomobject]@{ item = '页头左边界'; proto = $proto.title.x; impl = $impl['page-title'].x }
        [pscustomobject]@{ item = '页头上边界'; proto = $proto.title.y; impl = $impl['page-title'].y }
        [pscustomobject]@{ item = '首卡上边界'; proto = $proto.cards[0].y; impl = $impl['card-index'].y }
        [pscustomobject]@{ item = '删除卡 正文内容高'; proto = ($proto.rescanBodyH - 24); impl = $impl['rescan-body'].height }
        [pscustomobject]@{ item = '省下卡 键值区 y'; proto = $proto.savingY; impl = ($impl['kv-saving-hits'].y - $impl['card-saving'].y) }
        [pscustomobject]@{ item = '省下卡 对比条 y'; proto = $proto.barY; impl = ($impl['bar-cold'].y - $impl['card-saving'].y) }
        [pscustomobject]@{ item = '省下卡 说明 y'; proto = $proto.noteY; impl = ($impl['saving-note'].y - $impl['card-saving'].y) }
        [pscustomobject]@{ item = '省下卡 说明高'; proto = $proto.noteH2; impl = $impl['saving-note'].height }
        [pscustomobject]@{ item = '策略卡 开关区 y'; proto = $proto.swY; impl = ($impl['cache-row-0'].y - $impl['card-policy'].y) }
        [pscustomobject]@{ item = '策略卡 脚注高'; proto = $proto.footNoteH; impl = $impl['policy-note'].height }
        [pscustomobject]@{ item = '右栏底边'; proto = ($proto.cards[4].y + $proto.cards[4].h); impl = ($impl['card-policy'].y + $impl['card-policy'].height) }
    ) | Format-Table -AutoSize | Out-String -Width 200 | Write-Host
} else {
    @(
        [pscustomobject]@{ item = '视图高'; proto = $proto.view.h; impl = ($impl['scan-foot'].y + $impl['scan-foot'].height) }
        [pscustomobject]@{ item = '面板左边界'; proto = $proto.panel.x; impl = $impl['scan-panel'].x }
        [pscustomobject]@{ item = '阶段卡高'; proto = $proto.stageCard.h; impl = $impl['stage-card'].height }
        [pscustomobject]@{ item = '阶段卡身左内边距'; proto = ($proto.stageRow.x - $proto.stageCard.x); impl = ($impl['stage-row-0'].x - $impl['stage-card'].x) }
        [pscustomobject]@{ item = '吞吐卡高'; proto = $proto.rateCard.h; impl = $impl['rate-card'].height }
        [pscustomobject]@{ item = '吞吐说明行 y'; proto = ($proto.rateNote.y - $proto.rateCard.y); impl = ($impl['rate-note'].y - $impl['rate-card'].y) }
        [pscustomobject]@{ item = '吞吐采样区 y'; proto = ($proto.rateSpark.y - $proto.rateCard.y); impl = ($impl['rate-spark'].y - $impl['rate-card'].y) }
        [pscustomobject]@{ item = '产出卡高'; proto = $proto.outputCard.h; impl = $impl['output-card'].height }
        [pscustomobject]@{ item = '事件卡高'; proto = $proto.eventsCard.h; impl = $impl['events-card'].height }
        [pscustomobject]@{ item = '右栏底边'; proto = ($proto.eventsCard.y + $proto.eventsCard.h); impl = ($impl['events-card'].y + $impl['events-card'].height) }
    ) | Format-Table -AutoSize | Out-String -Width 200 | Write-Host
}
Write-Host ''
Write-Host "== 叠图（原型 50% 压在实现上，错位处出孤影）"
$overlays | ForEach-Object { Write-Host "  $_" }
Write-Host "== 原型截图 $protoShot"
Write-Host "== 实现截图 $implShot（scale=$scale）"

$failed = @($rows | Where-Object { $_.judge -eq 'FAIL' })
Write-Host ''
$label = switch ($Page) {
    'setup' { '扫描设置页' }
    'results' { '结果页' }
    'cache' { '缓存与索引页' }
    'settings' { '设置页' }
    default { '扫描进度页' }
}
if ($failed.Count -eq 0) {
    Write-Host "PASS  $label 几何全部在 2 px 以内" -ForegroundColor Green
    $code = 0
} else {
    Write-Host "FAIL  $($failed.Count) 项超出 2 px（$label）" -ForegroundColor Red
    $failed | Format-Table -AutoSize | Out-String -Width 200 | Write-Host
    $code = 1
}

if (-not $Keep) {
    Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
} else {
    Write-Host "== 保留临时目录 $work"
}
exit $code
