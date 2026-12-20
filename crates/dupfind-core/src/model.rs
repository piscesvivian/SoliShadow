//! 数据模型与阶段定义。
//!
//! 这里的类型刻意不关心"判定"（保留 / 删除）——那是 UI 层的事。
//! 内核只回答一个问题：**哪些文件的字节是同一份**。

use std::path::PathBuf;
use std::time::SystemTime;

/// 读多少。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Confirm {
    /// 只读前缀 64 KiB。快，但只对"小于等于前缀长度"的文件是精确结论。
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
    pub follow_links: bool,
    /// 全量哈希缓存。命中就不必再读这个文件。
    pub cache: Option<crate::index::SharedIndex>,
}

impl Default for ScanConfig {
    fn default() -> Self {
        Self {
            min_size: 64 * 1024,
            confirm: Confirm::Full,
            follow_links: false,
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
    pub unique: u64,
    pub candidates: u64,
    /// 前缀阶段实际读到的字节
    pub prefix_bytes: u64,
    /// 全量阶段实际读到的字节
    pub full_bytes: u64,
    pub read_errors: u64,
    /// 全量阶段命中索引缓存、直接省掉读盘的文件数
    pub cache_hits: u64,
    pub groups: u64,
    pub wasted_bytes: u64,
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

#[derive(Clone, Debug, Default)]
pub struct ScanReport {
    pub groups: Vec<DupGroup>,
    pub stats: ScanStats,
}

/// 进度回调。必须 `Send + Sync`：前缀 / 全量阶段在 rayon 线程池里跑，
/// 每条流水都可能从不同线程打出来。
pub trait ProgressSink: Send + Sync {
    fn stage(&self, _stage: Stage, _detail: &str) {}
    fn file(&self, _kind: FileKind, _path: &std::path::Path, _size: u64) {}
    fn group(&self, _size: u64, _count: usize, _hash: &[u8; 32]) {}

    /// 前缀阶段刚结束时的**候选组**：还没做全量校验，但已经可以给用户看了。
    /// 这是"边扫边看"的数据来源——用户不必等到最后一个阶段才知道有没有重复。
    fn provisional(&self, _size: u64, _files: &[FileEntry]) {}

    /// 用户点了停止。内核在每个阶段边界和枚举循环里检查它。
    fn cancelled(&self) -> bool {
        false
    }

    fn done(&self, _stats: &ScanStats) {}
}

/// 什么都不做的默认实现，给测试与库调用方用。
pub struct Silent;

impl ProgressSink for Silent {}
