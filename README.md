# rust-dup-files

基于 GPUI 的本地文件查重工具，图片优先。设计说明见 [`docs/design-spec.md`](docs/design-spec.md)，
可交互原型见 [`design/prototype.html`](design/prototype.html)（UI 已定稿）。

当前状态：**内核 M1**——枚举、分桶、前缀与全量校验、建议保留排序已跑通并通过测试；GUI 未开始。

## 结构

```
crates/dupfind-core     查重内核（不认识 UI，也不认识"删除"）
  enumerate.rs          T1 枚举 + 按大小分桶
  hash.rs               前缀 64 KiB / 全量 BLAKE3 / 逐字节复核
  ladder.rs             T1→T4 流水编排，rayon 并行
  naming.rs             "谁是原件"排序（无副本标记、名字短、目录浅）
crates/dupfind-cli      dupfind 命令行，先让流水端到端可见
design/                 交互原型与样张
docs/design-spec.md     设计说明
```

## 跑起来

```powershell
cargo run --release -p dupfind-cli -- scan D:\Photos --min-size 64k --csv dups.csv
```

```
--confirm sample|full|byte   采样确认 / 全量确认（默认）/ 全量+逐字节
--follow                     跟随符号链接
--top N                      终端只列前 N 组（0 = 全部）
-v                           打印文件流水（每个文件被淘汰的原因）
```

## 阶梯（设计文档 §8.3）

| 阶段 | 判据 | 读盘 |
| --- | --- | --- |
| T1 | 文件大小（元数据） | 0 |
| T2 | 前缀 64 KiB 的 BLAKE3 | 每文件 64 KiB |
| T3 | 全量 BLAKE3 | 仅前缀撞上的文件 |
| T4 | 逐字节（可选） | 仅即将删除者 |

前缀阶段存在的意义不是省那 64 KiB，而是让 T3 的读取量下降几个数量级。
全量阶段**重开句柄从头顺序读**，不续算前缀状态：两阶段之间要分组，1000 万文件的句柄或
BLAKE3 中间态（每份约 1.8 KiB）都留不住，fclones 也是这个做法。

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

11 个用例覆盖：完全重复识别、最小文件过滤、跨目录归并、建议保留排序、
**前缀相同但后半段不同必须分开**（采样模式会误判——这就是它只能当快速模式的原因）、
64 KiB 以内文件不重复读第二遍。

## 桌面端（dupfind-app）

```
cargo run -p dupfind-app
```

设置 `DUPDEMO=<目录>` 启动会直接把该目录当扫描根目录并跳到结果页，便于自检。

界面按 `docs/design-spec.md` 与已验收原型实现：左侧 56px 导航（设置/进度/结果/缓存）、104px 页头、43px 规则芯片栏、三栏结果页（组列表 308 / 组详情 / 预览 372）、56px 底部执行条（四个统计块 + 改判槽位 + 撤销/按规则重判/全部保留/移入回收站）。

两处实现要点：

- **颜色不跟组件库主题走**：`Tokens` 直接取原型 `[data-theme="dark"]` 的字面值，避免库升级后观感漂移。
- **栏宽按 DIP 显式计算**：`Window::bounds()` 返回物理像素，`px()` 是逻辑单位；本机 1920×1080 @200% 逻辑区只有 960×540，必须 `/ scale_factor()` 再排三栏，否则预览列与执行条会被挤出窗口。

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
| ntfs / raw MFT | — | 直读 MFT 枚举 | 暂未采用：需要卷句柄与管理员权限，风险高，留到 M2 |

## 测试

```
cargo test
```

11 个用例覆盖：完全重复识别、最小文件过滤、跨目录归并、建议保留排序、前缀碰撞（采样模式误判 vs 全量正确）、64 KiB 内文件不重复读第二遍，另有 hash / naming 单测。