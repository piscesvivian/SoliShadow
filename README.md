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
