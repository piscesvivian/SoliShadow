# rust-dup-files

基于 GPUI 的本地文件查重工具，图片优先。设计说明见 [`docs/design-spec.md`](docs/design-spec.md)，
可交互原型见 [`design/prototype.html`](design/prototype.html)（UI 已定稿）。

当前状态：**桌面端 v1.1 可用**——内核（枚举、分桶、前缀/全量/逐字节校验、索引缓存、只比对图片、
NTFS 直读、按介质调度）与四页主流程（扫描设置 / 进度 / 结果 / 缓存）都已接通，左下角齿轮另有独立
设置页（外观三态、语言、版本信息）；规则链（含像素更高）、
配置过期、搜索筛选、边扫边看、撤销与回收站还原、相似图片页签均可交互。NTFS 直读走
`ntfs-reader`（不再手写 kernel32 FFI），管理员权限下实测：枚举方式确认为直读、CSV 与目录遍历逐行一致；
整卷 `$MFT` 扫描有固定成本（本机 C: 盘 release 4.4 s），只扫小目录反而更慢，见 §8.2。USN 增量
与 LCN 排序留在设计文档 §12 注明为后续项。

## 结构

```
crates/dupfind-core     查重内核（不认识 UI，也不认识"删除"）
  enumerate.rs          T1 枚举 + 按大小分桶 + 只比对图片
  volume.rs             NTFS 直读：ntfs-reader 扫 $MFT（大小/时间/硬链接/路径），失败回退遍历
  device.rs             介质探测（NVMe/SSD/HDD/USB/网络）与并发/前缀策略
  hash.rs               前缀 64 KiB（慢盘 32 KiB）/ 全量 BLAKE3 / 逐字节复核
  ladder.rs             T1→T4 流水编排，按设备分 rayon 池，分阶段进度回调
  naming.rs             "谁是原件"排序（无副本标记、名字短、目录浅）
  similar.rs            相似图指纹（dHash）、汉明距离、BK-tree 领队聚类
crates/dupfind-cli      dupfind 命令行，先让流水端到端可见
crates/dupfind-app      GPUI 桌面端（设置 / 进度 / 结果 / 缓存）
  state.rs              扫描输入、判定（规则链 + 手动覆盖）、历史栈、过期与删除
  rules 相关            state.rs 的 `KeepRule` / `RuleState` / `best_index`
  similar.rs            相似图解码管道（9×8 灰度 → dHash）
  ops.rs                删除记录（ops.log）与回收站按原始路径还原
  prefs.rs              本机配置（config.toml：外观 / 语言 / 保护区）
  ui.rs / ui/*.rs       导航、页头、规则栏、执行条；results / progress / setup / cache / compare / sim
design/                 交互原型与样张
docs/design-spec.md     设计说明
tools/accept.ps1        驱动真实窗口的端到端验收
```

## 跑起来

```powershell
cargo run --release -p dupfind-cli -- scan D:\Photos --min-size 64k --csv dups.csv
```

```
--confirm sample|full|byte   采样确认（默认）/ 全量确认 / 全量+逐字节
--follow                     跟随符号链接
--images-only                只比对图片（枚举阶段跳过其他类型）
--no-mft                     不用 NTFS 直读，强制目录遍历
--top N                      终端只列前 N 组（0 = 全部）
-v                           打印文件流水（每个文件被淘汰的原因）
```

## 阶梯（设计文档 §8.3）

| 阶段 | 判据 | 读盘 |
| --- | --- | --- |
| T1 | 文件大小（元数据） | 0 |
| T2 | 前缀的 BLAKE3（默认 64 KiB；有 USB/网络盘时整轮 32 KiB） | 每文件一个窗口 |
| T3 | 全量 BLAKE3 | 仅前缀撞上的文件 |
| T4 | 逐字节（可选） | 仅即将删除者 |

前缀阶段存在的意义不是省那 64 KiB，而是让 T3 的读取量下降几个数量级。
全量阶段**重开句柄从头顺序读**，不续算前缀状态：两阶段之间要分组，1000 万文件的句柄或
BLAKE3 中间态（每份约 1.8 KiB）都留不住，fclones 也是这个做法。

读取按设备分队列：NVMe 16 / SATA SSD 8 / HDD 2 / USB 1 个线程各跑一个 rayon 池，
慢盘不会和快盘抢带宽。前缀窗口取所有位置的最小值，保证同一大小桶里的指纹仍然可比。

枚举在 NTFS 上优先直读 MFT（`ntfs-reader` 扫 `$MFT`），需要管理员权限；拿不到卷句柄
或不在 NTFS 上时自动回退目录遍历，设置页会注明上轮为什么回退。

## 实测（本机 NVMe，release，文件已在页缓存里）

500 个 1 MiB 文件（250 组重复，50% 重复率）：

```
读取量  前缀 31.2 MB / 全量 500.0 MB
耗时    0.15s   →  3.5 GB/s，3.4k 文件/s
```

冷盘与慢盘（SATA / HDD / USB 2.0）的估算见设计文档 §8.4；"100 万文件 10 分钟"只在 NVMe 上成立。

## 测试

```powershell
cargo test --workspace
```

41 个用例覆盖：完全重复识别、最小文件过滤、跨目录归并、建议保留排序、
**前缀相同但后半段不同必须分开**（采样模式会误判——这就是它只能当快速模式的原因）、
64 KiB 以内文件不重复读第二遍、只比对图片的过滤与计数、索引命中免读字节、
跨位置分设备队列仍能配对、相似图解码与聚类、NTFS 直读不可用时回退、规则链像素优先级，
另有 hash / naming / 索引 roundtrip / 缩略图生成 / MFT 路径还原与根过滤 /
config.toml 读写与未知节保留 / ops.log JSON Lines 读写与坏行跳过 等单测。

## 桌面端（dupfind-app）

```
cargo run -p dupfind-app
```

界面按 `docs/design-spec.md` 与已验收原型实现：左侧导航（设置 / 进度 / 结果 / 缓存，带完成与过期标记）、
104px 页头、结果页工具条（图片/文件页签、搜索、撤销/重做、重新扫描）、43px 规则栏、三栏结果页
（组列表 / 组内卡片 / 预览，窗口 ≥1240 DIP 时出现预览）、56px 底部执行条（统计块 + 固定改判槽位 + 撤销/重做/全部保留/移入回收站）。

交互要点：

- **规则可开关**：①无副本标记 ②文件名更短 ③受保护文件夹 ④像素更高 ⑤创建更早；任一开关切换即全库重算，
  手动改判单独一套覆盖值，底部固定槽位显示"手动改判 N 处 · 恢复规则结果"。
  像素规则只读文件头取宽高，后台补读；字节相同的重复组里宽高必然相同（规则自然打平），
  它真正起作用的是相似组——领队按像素数最多选。
- **相似图片**：结果页第三个页签。精确重复之后按 64 位 dHash 聚类（汉明 ≤ 8），
  卡片显示与领队的相似度百分比与尺寸。相似组字节不同，**不进删除队列**，只提供显示 / 复制路径 / 保护文件夹。
- **配置改动 = 结果过期**：最小文件 / 确认级别 / 只比对图片改动后，结果页出现琥珀条、导航带标记、
  执行按钮禁用，可一键还原配置或重新扫描。索引 / MFT 开关只影响速度，不标过期。
- **边扫边看**：扫描中结果页顶部有 38px dock，已确认的组实时出现；中止后诊断条给出阶段、已读量、
  "为什么是空的"闸门清单与已有结果 CSV 导出。
- **保护区落盘**：写进 `%LOCALAPPDATA%\dupfind\config.toml` 的 `[protected] dirs`，目录级前缀匹配，命中即永不计入待删；设置页、规则栏浮层、预览/右键都能加。
- **删除可回退**：执行前 dry-run，执行只进回收站，并往 `ops.log` 追加一条 JSON Lines 记录（批次时间 / 原路径 / 回收站条目 / 文件数 / 字节数）；结果页与缓存页都能按记录把这一批从回收站还原，
  重启后仍可还原。
- **快捷键**：J/K 切组、X 改判、1–9 选组内文件、Ctrl+Z / Ctrl+Shift+Z 撤销重做、Esc 关浮层；搜索框聚焦时自动让位。

两处实现要点：

- **颜色跟着组件库主题走**：`Tokens` 从 `cx.theme()` 取语义色，深/浅色由组件库主题切换，应用不持有第二套色板。
- **栏宽按 DIP 显式计算**：本机实测 `Window::bounds()` 已是 DIP（1440 宽窗口在 200% 缩放下报 1440），
  只有 `viewport_size()` 明显大于外框时才按物理像素处理并除 scale；否则窗口会被误判成 720 宽，
  预览列永远不出现。

结果页支持三种排序：释放空间、副本数、创建时间（组内最早 mtime）。排序只改显示顺序，不动判定结果。

## 选用的 crate

| crate | 版本 | 用途 | 结论 |
| --- | --- | --- | --- |
| gpui | 0.3.0 | GPU 渲染与桌面窗口（Zed） | 采用（经 gpui-kit 引入） |
| gpui-kit | 1.0.0 | 组件与主题（longbridge） | 采用 |
| blake3 | 1.x | 内容哈希 | 采用，单块工作量小于 SHA-256 且可并行 |
| rayon | 1.x | 阶段内并行 | 采用 |
| walkdir | 2.x | 目录枚举 | 采用（v1 够用） |
| rfd | 0.17.2 | 文件夹选择框 | 采用 |
| trash | 5.2.9 | 移入回收站 | 采用，删除只走回收站 |
| jwalk | 0.9.0 | 并行遍历 | 未采用：crates.io 已标注 "Use dua-core instead" |
| ntfs-reader | 0.6 | 活卷 `$MFT` 直读（Windows only） | 采用：唯一同时覆盖活卷、MFT 扫描、硬链接、大小/时间与 USN 增量；需管理员，失败自动回退 |
| mft | 0.11 | 解析导出的 `$MFT` 流 | 未采用：没有活卷层，要自写"打开卷 → 连续 `$MFT`"适配 |
| ntfs-core | 0.10 | 纯 Rust NTFS 解析（任意 `Read+Seek`） | 未采用：卷层仍需自建，活卷读取不在范围内 |
| image | 0.25 | 解码 / 缩略图 / 相似图 | 采用（仅应用层与 CLI，内核不认格式） |

## 测试

```
cargo test
```

41 个用例覆盖：完全重复识别、最小文件过滤、跨目录归并、建议保留排序、前缀碰撞（采样模式误判 vs 全量正确）、64 KiB 内文件不重复读第二遍，另有 hash / naming / 索引 roundtrip / 缩略图生成 / 相似图聚类 / MFT 路径还原 / 介质策略 / config.toml 读写 / ops.log JSON Lines 单测。

## 配置文件（config.toml）

可编辑的设置只有一处：`%LOCALAPPDATA%\dupfind\config.toml`（`serde` + `toml` 读写，首次启动自动生成）。
分节、带注释、可手改；界面上改外观 / 语言 / 保护区都会写回这里，自己加的节（比如 `[mine]`）保存时原样保留。

```toml
[appearance]
theme = "auto"   # auto 跟随系统 / dark 深色 / light 浅色

[language]
lang = "zh"      # zh 中文 / en 英文

[protected]
dirs = ["D:\\Photos"]   # 目录前缀匹配，命中即永不计入待删
```

早先分散的 `prefs.txt` / `protected.txt` 已随配置统一删掉，只剩这一个文件。

本机数据目录（`%LOCALAPPDATA%\dupfind`）里其余几项都不是配置：

| 文件 | 内容 | 删掉的后果 |
| --- | --- | --- |
| `config.toml` | 外观、语言、保护区 | 回默认值（跟随系统 + 中文 + 无保护区） |
| `index.bin` | 哈希索引缓存（`DUPIDX` 二进制） | 下次冷扫重建，只是变慢 |
| `ops.log` | 删除记录（JSON Lines：批次时间 / 原路径 / 回收站条目 / 文件数 / 字节数） | 不能跨启动按记录从回收站还原 |
| `thumbs/` | 320 px 缩略图缓存 | 按需重建 |

## 索引缓存

```
cargo run --release -p dupfind-cli -- scan <目录> --index <缓存文件>
```

自定义二进制格式（`DUPIDX` + 版本号 + 定长记录），按 `路径 + 大小 + mtime` 定位，命中就不读盘。实测 500 个 1 MiB 文件：冷跑 0.33 s / 读 500 MB，热跑 0.03 s / 读 0 B，重复组结果一致。mtime 变过的文件自然算未命中，不需要额外的失效逻辑。

桌面端「缓存与索引」页开箱即用，默认落盘在 `%LOCALAPPDATA%\dupfind\index.bin`，可一键清空。

## 缩略图

列表与对比视图一律读 320 px JPEG 缩略图（`%LOCALAPPDATA%\dupfind\thumbs`，键 = blake3(路径+大小+mtime)），原图不在列表里解码。这是 1M 级文件、10W 级重复的前提：一张 24 MP 图解码后是 96 MB 纹素，同一时刻只能存在一张。缓存页可看占用、清空后按需重建。

## 实测数据

```
# 8000 个 4 KiB 文件（4000 组重复）
dupfind scan %TEMP%\dupfind-scale --min-size 1k
```

冷跑 0.38 s（约 2.1 万文件/秒，枚举与前缀阶段主导），折算 100 万文件约 50 s，远低于 10 分钟的目标；大文件场景受介质带宽约束，NVMe 上 1 GiB/s 的 BLAKE3 吞吐意味着 600 GB 素材约 10 分钟，USB 2.0 上则应先只跑前缀阶段（`--confirm sample` 只读 128 KiB/文件）。