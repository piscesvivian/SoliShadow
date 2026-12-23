//! 一次判定的账：组数 / 待删 / 保留 / 可释放，以及确认层要列的路径样本。
//!
//! 执行条与执行前确认层报的是同一份数字，算法放在这里，两处都只负责排版。
//! 这一层不碰 GPUI：输入是每组文件数、已算好的待删数量与字节数。

use std::path::PathBuf;

/// 判定汇总。`keep` 是"组内文件总数 − 待删"。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Verdict {
    pub groups: usize,
    pub delete: usize,
    pub keep: usize,
    pub bytes: u64,
}

impl Verdict {
    /// `files_per_group` 每个元素是一组的文件数；待删与字节数由状态层算好。
    pub(crate) fn of(
        files_per_group: impl Iterator<Item = usize>,
        delete: usize,
        bytes: u64,
    ) -> Self {
        let (groups, total) = files_per_group.fold((0, 0), |(g, n), files| (g + 1, n + files));
        Self {
            groups,
            delete,
            keep: total.saturating_sub(delete),
            bytes,
        }
    }
}

/// 确认层只列前 `limit` 条路径 + 剩余数量：60 万文件级别列全既卡死也没人看。
///
/// 返回（前 limit 条路径的显示串，还没列出的条数）。
pub(crate) fn sample(paths: &[PathBuf], limit: usize) -> (Vec<String>, usize) {
    let shown: Vec<String> = paths
        .iter()
        .take(limit)
        .map(|p| p.to_string_lossy().to_string())
        .collect();
    let rest = paths.len().saturating_sub(shown.len());
    (shown, rest)
}
