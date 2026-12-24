# 整站自审 · 2026-12-22

自审对象：solishadow-app（提交 `fe9c1b6` + 当日工作区改动）。
取证方式：`GPUI_KIT_DRIVER=stdin` 驱动真实窗口逐页**真实操作**（点页签 / 拉滚动 / 右键 / 切排序 / 开合开关 / 切主题与语言 / 关窗重开），
几何用 driver 读元素 bounds，颜色用截图取像素，字号 / 颜色 / 圆角一律对照 `design/prototype.html` 的 token 表（`--fs-*`、`--*`、`--r-*`），不目测。

视口：1024×640、1280×800、1440×900、1440×800。

> 扫描进度页的骨架改造是本轮唯一改动；其余页面**只审不改**（结果页正在另一路重构中，若与他们的改动冲突以他们为准）。

---

## 1. 已修：扫描进度页从固定布局改为全站同一套骨架

**改动**：[page.rs](../../crates/solishadow-app/src/pages/progress/page.rs) `AppState::render_progress`

| 项 | 改前（照原型 `#view-scan`） | 改后（与设置 / 缓存 / 扫描设置同一条骨架） |
| --- | --- | --- |
| 内容宽度 | `max_w(1120)` + `mx_auto()` 居中 | 吃满内容区，无上限 |
| 内边距 | 四边 24 | 左右 24 / 上 16 / 下 24（`px_6 pt_4 pb_6`） |
| 两栏 | `1fr / 360`，间距 16 | `1fr / 320`，间距 24（`PageShell` 的 side 宽与 gap） |
| 窄窗口 | 继续 1fr/360，左栏被挤到切字 | 内容区不足 792 时右栏落到左栏下面（单栏，宁可长一屏） |
| 滚动 | 整块纵向滚动 | 不变，仍是整块纵向滚动（覆盖式滚动条不占宽） |

driver id 全部保留：`scan-wrap / scan-panel / scan-top / scan-title / scan-sub / scan-actions / scan-pause /
scan-total / scan-total-bar / scan-total-line / scan-pct / scan-cols / scan-main / scan-side /
stage-* / feed-* / rate-* / output-card / events-card / scan-foot / foot-*` 一个没动。

### 前后实测（DIP，窗口客户区绝对坐标）

| 视口 | 改前 | 改后 |
| --- | --- | --- |
| 1024×640 | 面板 790，左栏 **414**，右栏 360 @x=640，底栏 y=831（要滚才见） | 面板 790，左栏 **446**，右栏 320 @x=680，右边缘 1000 = 1024−24，滚到底后底栏 y=572.5 可见 |
| 1280×800 | 面板 1046，左栏 670，右栏 360 @x=896 | 面板 1046，左栏 **702**，右栏 320 @x=936，右边缘 1256 = 1280−24 |
| 1440×900 | 面板 **1120 居中**（左右各 67 px 留白），左栏 744 | 面板 **1206**（右边缘 1416 = 1440−24），左栏 862，右栏 320 @x=1096 |
| 1440×800 | — | 面板 1206，滚到底后底栏 y=732.5 可见 |
| 900 / 800 / 720 宽 | 左栏 290 / 190 / **110**（开始切字） | ≤978 宽自动单栏，左栏不再被压窄 |

结论：四个视口都没有横向溢出（右边缘恒为「窗口宽 − 24」），没有内容被裁，滚动能到底。

- 截图：`design/shots/audit/progress-before-{1024x640,1280x800,1440x900}.png`、`progress-after-{1024x640,1280x800,1440x900,1440x800}.png`、`progress-after-1024x640-bottom.png`
- 几何门禁：`pwsh tools\visual-accept.ps1 -Page progress` → **PASS（全部 ≤ 2 px）**，叠图 `design/shots/accept/progress-*-overlay.png` 已刷新。
  > 本次同步改了该脚本的进度页口径：注入同一组骨架规则（`.scan-wrap` 内边距、`.scan-panel` 宽度、`.scan-cols` 320/24），
  > 量到的仍是「原型 CSS + 新骨架」的几何，字号 / 颜色 / 圆角仍逐项取自原型。

---

## 2. 缺陷清单（除第 1 节外均未改动）

| # | 页面 | 复现步骤 | 现象 | 真因定位 | 严重度 | 违反原型 |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | 扫描设置 | 打开页面，看每个位置行右侧 | 锁形开关渲染成**空白白方块**（30×28），看不到锁图标；这是保护区唯一入口 | [locations.rs](../../crates/solishadow-app/src/pages/setup/locations.rs) `lock` 按钮：`Icon::new(IconName::LockOpen/Lock).with_size(15)`，图标没有按按钮态着色 / 资源未解析 | 高 | 是（原型 `.loc-lock svg` 15 px 描边锁） |
| 2 | 扫描设置 | 点 `D:\Photos` 行右侧锁形按钮 | 保护区**没有切换**：无「保护中」徽标（`loc-badge-0` 查不到），规则栏「保护」标签仍是「未设置」 | 同上：`clickable("loc-lock-{ix}", lock)` 包裹层 + `Button::on_click(protect_dir)`；driver 点击落点未被按钮吃掉 | 高（需人工复核一次） | 是（原型点即切换 `loc-lock.on` + 显示「保护中」） |
| 3 | 扫描进度 | 设置里切 English，回进度页 | 标题「正在扫描」、副标题「620809 个文件 · 2 个位置」、「已用 … 剩余 …」「确认级别：」、阶段计数「… 个文件」、四段细节文案、「队列」「读取失败」「候选 N · 跳过 N · 异常 N」、「候选组（待校验）」「索引命中（免读盘）」全是中文 | i18n 缺键：[i18n.rs](../../crates/solishadow-app/src/i18n.rs) `en()` 没有「正在扫描 / 队列 / 候选组（待校验） / 索引命中（免读盘）」；另有一批是硬编码中文：`progress/page.rs` `progress_top`/`progress_total`、`progress/ledger.rs` `meta`、`progress/side.rs` `progress_rate`/`progress_events`/`progress_output`、`progress/feed.rs` 表头 | 中 | 是（原型为同一套双语） |
| 4 | 重复结果 | 同上切 English | 工具条「用时 4 分 38 秒 · 读取 21.4 GB」、分组表头「8 组」、脚注「显示 8 组 · 继续滚动加载」、撤销/重做 tooltip、「已出 N 组」仍是中文；组头按钮「保留最旧名」也是中文 | [toolbar.rs](../../crates/solishadow-app/src/pages/results/toolbar.rs) `render_groups_head` / `render_groups_foot` / `render_toolbar` / `render_scan_dock` 直接写死中文 | 中 | 是 |
| 5 | 重复结果 | 切 English 看第三个页签 | 「相似图片」页签仍是中文 | [i18n.rs](../../crates/solishadow-app/src/i18n.rs#L414) 第 414 行：`// ── 相似图（v1.1）──        "相似图片" => "Similar images",` —— 注释把词条本身吞掉了，这一条从未生效 | 中 | 是 |
| 6 | 全站（深色 / 浅色） | 切深色，看 hover 块、次级文字、描边 | 深色下次级块比原型更亮；次级文字（`.faint`）比原型更深；细描边比原型更浅 | [palette.rs](../../crates/solishadow-app/src/palette.rs) `apply()`：`muted = 0x1b1f24`（原型 `--surface-2` = `#181b20`）；[tokens.rs](../../crates/solishadow-app/src/app/tokens.rs) `tokens()`：`border_strong = th.border`（原型 `--border-strong` `#2f343c`/`#d2d7de`），且没有 `faint` 语义，全部退化成 `muted_foreground` `#828a95`→实际 `#5d6470` | 低 | 是 |
| 7 | 缓存与索引 | 点「清理缓存…」 | 立即清空（无确认、无提示）；「已索引文件 0 / 索引大小 —」但同一张卡「命中率 100.0%（583912/583912）」「本轮命中 583912」还是旧值，数字自相矛盾 | `pages/cache/index.rs` 命中率行取 `self.stats`（本轮扫描统计）而不是 `index_stat`；`state` 的 `clear_index` 只清索引、不重置展示统计，也没有原型那句 toast | 中 | 部分（原型点击给 toast 反馈） |
| 8 | 重复结果 | 看文件卡右下「改为保留 / 改为删除」 | 呈**纯文字链接**，没有原型 `.tile-toggle` 的 success-soft / danger-soft 底色与 20 px 高胶囊 | [file_card.rs](../../crates/solishadow-app/src/components/file_card.rs) `FileCard` 的 flip 按钮只设了文字色 | 低 | 是 |
| 9 | 重复结果 | 看组头按钮与规则链 | 按钮写「保留最旧名」，规则链写「② 文件名更短」，i18n 只有「保留最短名」；按钮内部 id 仍是 `keep-shortest`，动作按 mtime 取最早，三者互相矛盾；英文下这条文案无译文 | [detail.rs](../../crates/solishadow-app/src/pages/results/detail.rs#L105) `tr("保留最旧名")`；[overrides.rs](../../crates/solishadow-app/src/state/overrides.rs#L159-L167) 动作口径 | 低 | 是（原型按钮＝「保留最短名」） |
| 10 | 左侧导航 | 切 English | 品牌副标题「Duplicate finder」在 186 px 导航里被截成「Dupli…」，且没有 tooltip | [nav.rs](../../crates/solishadow-app/src/app/nav.rs) `render_nav` 的 `brand-sub` | 低 | 否（原型只有中文，属新增状态） |
| 11 | 设置 | 切 English 看「构建」 | 值是「Debug（本地）」，中英混排 | [version.rs](../../crates/solishadow-app/src/pages/settings/version.rs#L23) | 低 | 否（原型无此状态） |
| 12 | 扫描设置 / 缓存 / 设置 / 进度 | 试「滚到底」 | 页面本身能滚，但滚动容器**没有 test_support id**：`scroll id:setup-body` 直接报 "no element matches"，自动化无法断言这四页是否真能到底 | [page_shell.rs](../../crates/solishadow-app/src/components/page_shell.rs#L89-L114) 滚动行只写了 `.id(self.id)`，没写 `.test_support()` | 中（可测性） | — |
| 13 | 结果页右键 / 排序 | 右键文件卡、点开排序 | 菜单能弹出、能点（见截图），但不在无障碍树里：`find role:menu` 命中 0，读屏与键盘无法操作 | [ctx_menu.rs](../../crates/solishadow-app/src/app/ctx_menu.rs) 自绘行没有 role / aria；排序菜单同理由组件库弹出层承载 | 低 | — |
| 14 | 重复结果快捷键 | driver 发 `x` / `j` / `k` / `secondary-z` | 「待删 43」始终不变、右侧组名不变（`fix2-01-j.png` / `fix2-02-k.png`） | 代码路径看起来是对的（[selection.rs](../../crates/solishadow-app/src/state/selection.rs#L149) `handle_key`）；怀疑 driver 合成按键没进 [main.rs](../../crates/solishadow-app/src/main.rs#L45) 的 `cx.observe_keystrokes`。**需人工按键复核**：若人工也无效，则为「快捷键整体失效」，严重度升到高 | 待定 | 是（原型有 J/K/X/⌘Z） |
| 15 | 扫描进度（英文） | 看总进度行 | 「剩余 估算中」多了一个空格；`human_duration` 在英文下仍输出「分 / 秒」 | `progress/page.rs` `progress_total` 的 `format!("已用 {elapsed} · 剩余 {remain}")` + `state` 里的 `human_duration` 中文字面量 | 低 | 否（原型只有中文） |
| 16 | 全站页头 | 对比原型 `.page-title` | 标题字重 600，原型是 650 | `page_head.rs` / `progress/page.rs` 用 `FontWeight::SEMIBOLD`（600），原型 `.page-title{font-weight:650}`；`--fs` 与行高一致 | 低 | 是 |
| 17 | 重复结果规则栏 | 1280 宽看规则栏最右 | 「先满足者胜：无副本标记 → 文件名更短 → 受保护…」被截断，无换行 / tooltip | [rules_bar.rs](../../crates/solishadow-app/src/app/rules_bar.rs)（原型 `.rulesbar .sel-tags` 允许 `flex-wrap`） | 低 | 是 |
| 18 | 对比页 | 打开对比（无缩略图可用时） | 舞台整块空白，没有原型 `.pv-stage .ext` 那种「格式字母 / 无法预览」占位 | [compare/page.rs](../../crates/solishadow-app/src/pages/compare/page.rs) 舞台只在有图时画图 | 低 | 是 |
| 19 | 相似图片 / 对比 | driver 查找内部元素 | `sim-list` `sim-detail` `cmp-stage` `cmp-slider` 全部查不到 → 这两页的内部几何无法自动化，只能截图目测 | `pages/sim/*.rs`、`pages/compare/page.rs` 内部块没挂 `test_support` id | 中（可测性） | — |

### 已验证正常（记下来免得下一轮误伤）

- **三栏底色**：结果页取色 左 `#ffffff` / 中 `#f6f7f9` / 右 `#ffffff`，与原型（只有中栏浅灰）一致。
- **分隔线**：分组列右边、预览列左边、工具条 / 规则栏 / 执行条上下边都在。
- **页签真生效**：重复图片 8 组 ↔ 重复文件 10 组 切换后，列表与「N 组」计数同步（`fix2-05-files-tab.png`）。
- **排序下拉真生效**：`按可释放空间 ▾` 弹出「释放空间 / 副本数 / 创建时间」，点「副本数」后按钮文案与列表顺序都变（`res-03-sort-menu.png`、`fix2-04-copies.png`）。
- **右键菜单**：文件卡弹出「在资源管理器中显示 / 复制文件路径 / 保护此文件夹」（`res-08-ctx.png`），位置行有独立菜单。
- **滚动真能到底**：文件卡区滚到底（`res-10-files-bottom.png`）、分组列表滚到底（`res-09-groups-bottom.png`）、进度页滚到底后底栏可见。
- **主题 / 语言落盘**：设置里切深色 + English → 关窗 → 同目录重开仍是深色 + English（`config.toml` 为 `theme="dark"` / `lang="en"`，`set-05-reopen.png`）。
- **空态与有数据态**：结果页 demo 18 组、缓存页命中/失效表、进度页四段台账都有数据态；相似图 0 组、对比无图两处空态见 #18。

---

## 3. 本次没覆盖到的

1. J/K/X/Ctrl+Z 的**真人按键**（driver 合成按键无效果，见 #14）。
2. 悬停被截断文字的 tooltip：进度页 / 位置行的截断靠 `truncate`，原型也没有 title，暂按一致处理；若要「hover 出全文」，两处都得补。
3. 真实文件系统上的「移入回收站 → 从回收站还原」链路（自审用 demo 数据，文件不存在）。
4. 相似图 / 对比页的内部几何（缺 driver id，见 #19）。

## 4. 复跑

```powershell
cargo build -p solishadow-app --features driver
pwsh tools\visual-accept.ps1 -Page progress        # 几何门禁（2 px）
pwsh tools\accept.ps1 -NoBuild                     # 扫描 → 结果 → 删除 的行为门禁
```

自审脚本（driver 场景 + 截图 + 取色）留在 `%TEMP%\solishadow-audit\`（`audit.ps1` / `drive.ps1`），不进仓库。
