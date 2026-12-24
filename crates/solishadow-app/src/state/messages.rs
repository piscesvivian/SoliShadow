//! 后台线程回给状态的单条消息，以及结果页要展示的快照类数据。
use std::path::PathBuf;

use solishadow_core::{Confirm, DeviceStat, FileKind, ScanReport, ScanStats, Stage};

use super::*;

pub enum Msg {
    Stage(Stage, String),
    /// 阶段内的进度：阶段、已完成、总数（0 = 未知）、该阶段累计读到的字节
    Progress(Stage, u64, u64, u64),
    File(FileKind, FileRow),
    /// 枚举完成：文件清单与每位置统计已经成型，此刻还没读一个字节的内容。
    /// 界面靠它把"要扫的是哪些文件"先立起来，不必等哈希阶段。
    Enumerated(ScanStats, Vec<DeviceStat>),
    /// 前缀阶段**增量**出现的候选组。同一个 `prefix` 会带着更多文件再来一次，
    /// 应用层按 (大小, 前缀哈希) 上插即可，不要清空已有结果。
    CandidateGroup {
        size: u64,
        prefix: [u8; 32],
        files: Vec<FileRow>,
    },
    /// 一个候选组定案：用精确组顶替占位组（`groups` 为空 = 全是假候选，删掉占位组）。
    Resolved {
        size: u64,
        prefix: [u8; 32],
        groups: Vec<GroupRow>,
    },
    Done(ScanReport, IndexStat),
    Stopped(ScanReport, IndexStat),
    /// 相似图比对开始（总数）
    SimilarStart(u64),
    /// 相似图进度：已解码 / 总数
    SimilarProgress(u64, u64),
    /// 相似图结束：分组、本次用到的图片清单（供重新比对）、已解码张数、失败张数
    SimilarDone(Vec<SimGroupRow>, Vec<FileRow>, u64, u64),
    /// 图片尺寸读完（规则④ / 预览用）
    Dims(Vec<(PathBuf, Option<(u32, u32)>)>),
}

/// 索引缓存的磁盘现状，给「缓存与索引」页展示。
///
/// 只有"库里有多少条 / 索引文件多大"两件事：命中的次数属于**这一轮扫描**的统计
/// （`ScanStats::cache_hits`），放在这里会变成两张卡各说一套数字。
#[derive(Clone, Debug, Default)]
pub struct IndexStat {
    pub path: PathBuf,
    pub entries: u64,
    pub bytes: u64,
}

/// 对比视图的两种看法：拖动分割线，或者左右并排。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CompareMode {
    Split,
    Side,
}

impl CompareMode {
    pub const ALL: [CompareMode; 2] = [CompareMode::Split, CompareMode::Side];

    pub fn label(self) -> &'static str {
        match self {
            CompareMode::Split => "拖动分割",
            CompareMode::Side => "并排",
        }
    }
}

/// 当前正在对比的一组里的两张图。
///
/// 组内可能有三五张，所以用 a/b 两个下标而不是只认前两张：
/// 底部的缩略图条负责改写这两个下标。
#[derive(Clone, Copy)]
pub struct Compare {
    pub a: usize,
    pub b: usize,
    /// 分割线位置（0..1），只有 Split 模式用
    pub split: f32,
    pub mode: CompareMode,
}

/// 一次批量改判的差量：改判前后的覆盖值（None = 按规则判定）。
#[derive(Clone)]
pub struct Change {
    pub path: PathBuf,
    pub before: Option<bool>,
    pub after: Option<bool>,
}

#[derive(Clone)]
pub struct Step {
    pub label: String,
    pub changes: Vec<Change>,
}

/// 影响结果集的配置快照。只有这三项会让结果"过期"；
/// 「使用索引列表」这类只影响快慢的选项不标脏（设计文档 §4）。
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ScanSnapshot {
    pub min_size: u64,
    pub confirm: Confirm,
    pub images_only: bool,
}

/// 中止诊断条的数据。
#[derive(Clone, Default)]
pub struct AbortInfo {
    pub stage: Option<Stage>,
    pub groups: usize,
    pub read: u64,
    pub total: u64,
}
