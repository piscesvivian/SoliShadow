# 壹影 · Solune

本地图片去重桌面工具：扫一遍硬盘，重复的只留一张，其余移入回收站。
全文只说一件事——**同一张图存了好几份，怎么安全地把多余的那几份挑出来删掉**。

名字取自「一堆重影里，只留一道影」：壹是留下，影是影像。英文 Solune 是把 solo（唯一）与 lune（月）拼起来的新词，
读作 /səˈluːn/，不是任何现成品牌。

![结果页](docs/screenshots/results.png)

设计说明见 [`docs/design-spec.md`](docs/design-spec.md)：界面结构与四页截图（§4）、关键交互（§5）、视觉规范与应用图标（§6）、桌面端实现要点（§13）。可交互原型见 [`design/prototype.html`](design/prototype.html)（UI 已定稿）。

> **改过名字**：本项目原叫「重影 / rust-dup-files」。现在 crate 名、二进制名、配置目录都换成了 `solune`；
> 首次以新名启动时会把旧的 `%LOCALAPPDATA%\dupfind` 整个搬到 `%LOCALAPPDATA%\solune`，
> 索引、缩略图、保护区和外观设置都跟着走，不用重扫、也不用重设保护区。

## 结构

```
crates/solune-core     查重内核（不认识 UI，也不认识"删除"）
  enumerate.rs          T1 枚举 + 按大小分桶 + 只比对图片
  volume.rs             NTFS 直读：ntfs-reader 扫 $MFT（大小/时间/硬链接/路径），失败回退遍历
  device.rs             介质探测（NVMe/SSD/HDD/USB/网络）与并发/前缀策略
  hash.rs               前缀 64 KiB（慢盘 32 KiB）/ 全量 BLAKE3 / 逐字节复核
  ladder.rs             T1→T4 流水编排，按设备分 rayon 池，分阶段进度回调
  naming.rs             "谁是原件"排序（无副本标记、名字短、目录浅）
  similar.rs            相似图指纹（dHash）、汉明距离、BK-tree 领队聚类
crates/solune-cli      solune 命令行，先让流水端到端可见
crates/solune-app      GPUI 桌面端（设置 / 进度 / 结果 / 缓存）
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
cargo run --release -p solune-cli -- scan D:\Photos --min-size 64k --csv dups.csv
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

## 桌面端（solune-app）

```
cargo run -p solune-app
```

界面按 `docs/design-spec.md` 与已验收原型实现：四页主流程 + 旁挂设置页，`gpui` 0.3 + `gpui-kit`。规格（几何、交互要点、快捷键、实现坑）见设计文档 §4 / §5 / §13。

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

## 配置文件（config.toml）

可编辑的设置只有一处：`%LOCALAPPDATA%\solune\config.toml`（`serde` + `toml` 读写，首次启动自动生成）。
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

本机数据目录（`%LOCALAPPDATA%\solune`）里其余几项都不是配置：

| 文件 | 内容 | 删掉的后果 |
| --- | --- | --- |
| `config.toml` | 外观、语言、保护区 | 回默认值（跟随系统 + 中文 + 无保护区） |
| `index.db` | 哈希索引缓存（SQLite 库） | 下次冷扫重建，只是变慢 |
| `ops.log` | 删除记录（JSON Lines：批次时间 / 原路径 / 回收站条目 / 文件数 / 字节数） | 不能跨启动按记录从回收站还原 |
| `thumbs/` | 320 px 缩略图缓存 | 按需重建 |

## 索引缓存

```
cargo run --release -p solune-cli -- scan <目录> --index <缓存文件>
```

索引是一张 SQLite 库（`crates/solune-index`）：单表 `files(id, size, path, dir, ext, mtime, prefix_len, prefix, hash)`，
按 `路径` 唯一、`size / dir / ext` 各带索引，按 `路径 + 大小 + mtime` 定位，命中就不读盘。实测 500 个 1 MiB 文件：冷跑 0.33 s / 读 500 MB，热跑 0.03 s / 读 0 B，重复组结果一致。mtime 变过的文件自然算未命中，不需要额外的失效逻辑。

桌面端「缓存与索引」页开箱即用，默认落盘在 `%LOCALAPPDATA%\solune\index.db`，可一键清空。

## 缩略图

列表与对比视图一律读 320 px JPEG 缩略图（`%LOCALAPPDATA%\solune\thumbs`，键 = blake3(路径+大小+mtime)），原图不在列表里解码。这是 1M 级文件、10W 级重复的前提：一张 24 MP 图解码后是 96 MB 纹素，同一时刻只能存在一张。缓存页可看占用、清空后按需重建。

## 实测数据

```
# 8000 个 4 KiB 文件（4000 组重复）
solune scan %TEMP%\solune-scale --min-size 1k
```

冷跑 0.38 s（约 2.1 万文件/秒，枚举与前缀阶段主导），折算 100 万文件约 50 s，远低于 10 分钟的目标；大文件场景受介质带宽约束，NVMe 上 1 GiB/s 的 BLAKE3 吞吐意味着 600 GB 素材约 10 分钟，USB 2.0 上则应先只跑前缀阶段（`--confirm sample` 只读 128 KiB/文件）。

## 许可

MIT，全文见 [`LICENSE`](LICENSE)。

## 免责声明（请先读这一段）

**这个工具会删文件。** 它的正常工作就是把重复的图片移进回收站，所以请把它当成一件有风险的工具来用：

1. **只进回收站，但不保证能捞回来。** 执行删除走系统回收站，本程序的「撤销 / 按记录还原」只对本机
   `ops.log` 里记过的批次有效。回收站被清空、被系统「存储感知」按策略清掉、或者回收站已满，
   文件就是真的没了；网络盘、部分可移动介质上未必有可用的回收站。**回收站不是备份。**
2. **第一次用，先小范围试。** 建议先在某个子目录上用「采样确认」跑一遍，翻一遍结果页的判定和预览，
   确认规则链挑出来的是你愿意删的那几份，再放开到大目录；重要目录先加进「保护区」。
3. **判定依据是内容哈希，不是你的记忆。** 采样确认（只读文件头若干 KB）理论上会把「前缀相同、后半段不同」
   的两张图判成重复；要求严格时把确认级别调到「全量确认」或「全量 + 逐字节」。
4. **不要拿它当唯一的防线。** 有备份的机器上再跑；跨盘符的「原件」如果被别的同步工具挪走，
   本程序不会知道。

按 MIT 许可「按现状」提供，不附带任何明示或暗示的担保。**因使用本程序造成的任何数据丢失、业务中断或
其他损失，作者与贡献者不承担责任。** 是否执行删除、删除哪些文件，始终由你自己判断和确认。