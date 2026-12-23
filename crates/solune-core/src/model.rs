//! 数据模型与阶段定义。
//!
//! 这里的类型刻意不关心"判定"（保留 / 删除）——那是 UI 层的事。
//! 内核只回答一个问题：**哪些文件的字节是同一份**。

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// 界面与枚举共用的图片判断：按扩展名，不读文件。
///
/// 放在内核里是为了让"只比对图片"开关与结果页的图片页签用同一份名单，
/// 否则两处各写一份，迟早出现"设置里算图片、结果页算文件"的分叉。
pub fn is_image_path(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .as_deref(),
        Some("jpg" | "jpeg" | "png" | "webp" | "gif" | "bmp" | "tif" | "tiff" | "avif")
    )
}

/// 读多少。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Confirm {
    /// 只读采样窗口（默认 8 KiB）。快，但同尺寸大文件可能只凭前缀就判成一组。
    Sample,
    /// 前缀 → 全量 BLAKE3（默认）。
    #[default]
    Full,
    /// 全量 + 对同组文件逐字节复核。
    Byte,
}

impl Confirm {
    pub fn label(self) -> &'static str {
        match self {
            Confirm::Sample => "采样确认",
            Confirm::Full => "全量确认",
            Confirm::Byte => "全量 + 逐字节",
        }
    }
}

/// 扫描阶梯的五个阶段，与设计文档 §8.3 的 T0–T4 一一对应。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// T1：枚举 + 按大小分组（零 I/O）
    Enumerate,
    /// T2：前缀哈希
    Prefix,
    /// T3：全量哈希
    Full,
    /// T4：逐字节复核
    Verify,
}

impl Stage {
    pub fn label(self) -> &'static str {
        match self {
            Stage::Enumerate => "枚举文件",
            Stage::Prefix => "前缀哈希",
            Stage::Full => "全量校验",
            Stage::Verify => "逐字节复核",
        }
    }
}

/// 一个候选文件在流水里的处置方式，用于"文件流水"视图。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    /// 进入比对
    Candidate,
    /// 同尺寸无对手，已排除
    Unique,
    /// 小于最小文件，跳过
    SkippedSmall,
    /// 读取失败 / 权限
    Error,
}

/// 一次扫描的全部输入。
#[derive(Clone, Debug)]
pub struct ScanConfig {
    /// 小于这个字节数的文件直接跳过（默认 64 KiB，与原型一致）。
    pub min_size: u64,
    pub confirm: Confirm,
    /// 前缀窗口（字节），整轮统一。0 = 按介质自动（慢盘 16 KiB / 快盘 64 KiB）。
    ///
    /// 窗口决定"前缀相同"这句话有多强：窗口越小读盘越少，但同尺寸大文件
    /// 在前缀阶段撞车的概率越高；这些假候选由全量确认兜住。
    pub prefix_len: usize,
    pub follow_links: bool,
    /// 只比对图片：枚举阶段就跳过视频、文档与压缩包。
    pub images_only: bool,
    /// 收集全部图片候选（不做大小分桶淘汰）。相似图比对要用全部图片，
    /// 而不仅是已经在精确结果里的那些，所以必须在枚举阶段留一份。
    pub collect_images: bool,
    /// NTFS 卷优先直读 MFT（`ntfs-reader` 扫 `$MFT`）。拿不到卷句柄时自动回退目录遍历，
    /// 所以这个开关的语义是"允许尝试"，不是"必须用"。
    pub use_mft: bool,
    /// 全量哈希缓存。命中就不必再读这个文件。
    pub cache: Option<crate::index::SharedIndex>,
}

impl Default for ScanConfig {
    fn default() -> Self {
        Self {
            min_size: 64 * 1024,
            confirm: Confirm::Full,
            prefix_len: crate::hash::PREFIX_LEN_SAMPLE,
            follow_links: false,
            images_only: false,
            collect_images: false,
            use_mft: true,
            cache: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct FileEntry {
    pub path: PathBuf,
    pub size: u64,
    pub mtime: Option<SystemTime>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ScanStats {
    pub files_seen: u64,
    pub bytes_total: u64,
    pub skipped_small: u64,
    /// 非图片类型、按「只比对图片」跳过的文件数
    pub skipped_nonimage: u64,
    pub unique: u64,
    pub candidates: u64,
    /// 前缀阶段实际读到的字节
    pub prefix_bytes: u64,
    /// 这一轮用的前缀窗口（字节）。界面要如实显示"前缀哈希 16 KB"还是 64 KB。
    pub prefix_len: u64,
    /// 全量阶段实际读到的字节
    pub full_bytes: u64,
    pub read_errors: u64,
    /// 全量阶段命中索引缓存、直接省掉读盘的文件数
    pub cache_hits: u64,
    /// 命中索引而**实际**省掉的读取字节：采样档 = 窗口长度（短文件按全文），
    /// 全量档 = 文件大小（缓存带下全量哈希才算）。不按文件大小无脑累加。
    pub cache_bytes: u64,
    pub groups: u64,
    pub wasted_bytes: u64,
    /// 这轮枚举走的哪条路（目录遍历 / NTFS 直读）
    pub enum_method: crate::enumerate::EnumMethod,
}

#[derive(Clone, Debug)]
pub struct DupGroup {
    pub size: u64,
    /// 全量模式为 BLAKE3 全量值；采样模式下只有前缀长度覆盖的内容被保证一致。
    pub hash: [u8; 32],
    /// 该组结论的强度：Sample 表示"只确认了前缀"。
    pub confidence: Confirm,
    /// 第一项是内核给出的建议保留项（最短名 / 无副本标记优先），仅作默认值。
    pub files: Vec<FileEntry>,
}

impl DupGroup {
    /// 删掉除一个之外能释放的字节。
    pub fn wasted(&self) -> u64 {
        self.size
            .saturating_mul(self.files.len().saturating_sub(1) as u64)
    }
}

/// 一个扫描位置在上一轮里的实际开销，给设置页的"介质 / 实测"用。
#[derive(Clone, Debug)]
pub struct DeviceStat {
    pub root: PathBuf,
    pub media: crate::device::Media,
    pub concurrency: usize,
    /// 枚举到的文件数
    pub files: u64,
    /// 枚举到的总字节
    pub bytes: u64,
    /// 前缀 + 全量阶段实际读到的字节
    pub read: u64,
}

#[derive(Clone, Debug, Default)]
pub struct ScanReport {
    pub groups: Vec<DupGroup>,
    pub stats: ScanStats,
    /// `ScanConfig::collect_images` 打开时收集到的全部图片（不受"同尺寸"淘汰影响）。
    pub images: Vec<FileEntry>,
    /// 按位置拆开的设备统计（介质、并发、文件数、读取字节）
    pub devices: Vec<DeviceStat>,
}

/// 进度回调。必须 `Send + Sync`：前缀 / 全量阶段在 rayon 线程池里跑，
/// 每条流水都可能从不同线程打出来。
///
/// 这一层的形状是由"边扫边看"决定的：**没有任何一个回调要求整阶段结束**。
/// 枚举完先报 [`ProgressSink::enumerated`]（文件清单成型，零字节内容读取），
/// 前缀阶段边算边用 [`ProgressSink::candidate_group`] 增量报候选组，
/// 每个候选组一被全量阶段定案就用 [`ProgressSink::resolve_group`] 顶替掉它。
/// 界面因此永远有东西可看，不必等最后一个文件。
pub trait ProgressSink: Send + Sync {
    fn stage(&self, _stage: Stage, _detail: &str) {}
    /// 某一阶段自己的进度：`done / total` 个文件，`bytes` 为该阶段累计读到的字节。
    ///
    /// 四个阶段各有分母，界面才回答得了"现在卡在哪一段、这段还剩多少"；
    /// 一根总进度条在百万文件上只会给出"还要很久"。
    fn progress(&self, _stage: Stage, _done: u64, _total: u64, _bytes: u64) {}
    fn file(&self, _kind: FileKind, _path: &std::path::Path, _size: u64) {}

    /// 枚举完成：文件清单已经成型（总数 / 候选数 / 每个位置的统计）。
    /// 此刻还没读过一个字节的文件内容，但界面已经能列出"要扫的是哪些文件"。
    fn enumerated(&self, _stats: &ScanStats, _devices: &[DeviceStat]) {}

    /// 前缀阶段**增量**出现的候选组：`prefix` 是这一组的抽屉键（大小 + 前缀哈希），
    /// 同一个键后续会带着更多文件再次到来（桶在长大），应用层按它上插即可。
    fn candidate_group(&self, _size: u64, _prefix: &[u8; 32], _files: &[FileEntry]) {}

    /// 一个候选组定案了：`groups` 是它拆分出来的精确组（空 = 全是假候选）。
    /// `size` + `prefix` 与 [`ProgressSink::candidate_group`] 的键一一对应，
    /// 用来顶替占位组（占位组可能一个精确组都拆不出来，所以大小要单独给）。
    fn resolve_group(&self, _size: u64, _prefix: &[u8; 32], _groups: &[DupGroup]) {}

    /// 用户点了停止。内核在每个阶段边界和枚举循环里检查它。
    fn cancelled(&self) -> bool {
        false
    }

    /// 用户点了暂停。内核在文件粒度上原地等待，不丢掉已经算完的部分。
    fn paused(&self) -> bool {
        false
    }

    fn done(&self, _stats: &ScanStats) {}
}

/// 什么都不做的默认实现，给测试与库调用方用。
pub struct Silent;

impl ProgressSink for Silent {}
