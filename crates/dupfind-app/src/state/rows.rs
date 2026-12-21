//! 结果的数据行：一个文件、一组重复、流水一条、一簇相似图。
use std::path::PathBuf;
use std::time::SystemTime;

use dupfind_core::{Confirm, DupGroup, FileEntry, FileKind, is_image_path};

#[derive(Clone)]
pub struct FileRow {
    pub path: PathBuf,
    pub name: String,
    pub dir: String,
    pub size: u64,
    /// 修改时间（拿不到就是 None）。用于「创建时间」排序与规则④。
    pub mtime: Option<SystemTime>,
}

impl FileRow {
    pub(crate) fn new(f: &FileEntry) -> Self {
        let mut row = Self::from_path(f.path.clone(), f.size);
        row.mtime = f.mtime;
        row
    }

    pub(crate) fn from_path(path: PathBuf, size: u64) -> Self {
        let name = path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let dir = path
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        Self {
            path,
            name,
            dir,
            size,
            mtime: None,
        }
    }

    pub fn is_image(&self) -> bool {
        is_image_path(&self.path)
    }
}

#[derive(Clone)]
pub struct GroupRow {
    pub hash: [u8; 32],
    pub size: u64,
    pub files: Vec<FileRow>,
    /// 前缀阶段先报出来的候选组，还没做全量校验
    pub provisional: bool,
}

impl GroupRow {
    pub fn from_core(g: &DupGroup) -> Self {
        Self {
            hash: g.hash,
            size: g.size,
            files: g.files.iter().map(FileRow::new).collect(),
            provisional: g.confidence == Confirm::Sample,
        }
    }

    pub fn wasted(&self) -> u64 {
        self.size.saturating_mul(self.files.len().saturating_sub(1) as u64)
    }

    pub fn has_image(&self) -> bool {
        self.files.iter().any(|f| f.is_image())
    }

    /// 预览/导出用的完整十六进制哈希。
    pub fn hash_hex(&self) -> String {
        let mut s = String::with_capacity(64);
        for b in &self.hash {
            s.push_str(&format!("{b:02x}"));
        }
        s
    }
}

/// 文件流水里的一行：状态 + 文件。
#[derive(Clone)]
pub struct FeedRow {
    pub row: FileRow,
    pub kind: FileKind,
}

/// 一簇相似图。第一项是领队，其余按与领队的汉明距离（越小越像）。
///
/// 相似图不是字节重复：这里不参与"每组留一份"，也不进删除队列；
/// 界面只需要展示"像到什么程度"，让用户自己去处理。
#[derive(Clone)]
pub struct SimGroupRow {
    pub files: Vec<FileRow>,
    /// 与领队的汉明距离（领队自己是 0）。
    pub dists: Vec<u32>,
    /// 每张图的原始尺寸（解码时顺带拿到），未知为 None。
    pub dims: Vec<Option<(u32, u32)>>,
}

impl SimGroupRow {
    pub fn similarity(&self, ix: usize) -> u32 {
        dupfind_core::similar::similarity(self.dists.get(ix).copied().unwrap_or(0))
    }

    /// 组内相似度区间，用于列表行的 "88–100%"。
    pub fn similarity_range(&self) -> (u32, u32) {
        let lo = self.dists.iter().copied().max().unwrap_or(0);
        (dupfind_core::similar::similarity(lo), 100)
    }

    pub fn pixels(&self, ix: usize) -> Option<(u32, u32)> {
        self.dims.get(ix).copied().flatten()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FeedFilter {
    All,
    Candidate,
    Skipped,
    Error,
}

impl FeedFilter {
    pub const ALL: [FeedFilter; 4] = [
        FeedFilter::All,
        FeedFilter::Candidate,
        FeedFilter::Skipped,
        FeedFilter::Error,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FeedFilter::All => "全部",
            FeedFilter::Candidate => "候选",
            FeedFilter::Skipped => "跳过",
            FeedFilter::Error => "异常",
        }
    }

    pub fn matches(self, kind: FileKind) -> bool {
        match self {
            FeedFilter::All => true,
            FeedFilter::Candidate => kind == FileKind::Candidate,
            FeedFilter::Skipped => {
                matches!(kind, FileKind::Unique | FileKind::SkippedSmall)
            }
            FeedFilter::Error => kind == FileKind::Error,
        }
    }
}
