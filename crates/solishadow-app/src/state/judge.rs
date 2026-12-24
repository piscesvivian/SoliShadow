//! 规则链求值：每组留哪一份，以及保护区这条硬否决。
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use solishadow_core::naming::copy_marker;

use super::*;

/// 组里最早的那个文件时间；拿不到时间戳的排在最后（`None` 视为最大）。
pub(crate) fn group_oldest(g: &GroupRow) -> Option<SystemTime> {
    g.files.iter().filter_map(|f| f.mtime).min()
}

/// 规则链求值：返回组内"该保留"的下标。
///
/// 逐条规则比较，先分出胜负的那条说了算；全部打平就按扫描器给出的顺序取第一份。
pub(crate) fn best_index(
    files: &[FileRow],
    rules: &RuleState,
    protected: &HashSet<PathBuf>,
    dims: &HashMap<PathBuf, Option<(u32, u32)>>,
) -> usize {
    let mut best = 0usize;
    for i in 1..files.len() {
        if compare_files(&files[i], &files[best], rules, protected, dims) == Ordering::Less {
            best = i;
        }
    }
    best
}

pub(crate) fn compare_files(
    a: &FileRow,
    b: &FileRow,
    rules: &RuleState,
    protected: &HashSet<PathBuf>,
    dims: &HashMap<PathBuf, Option<(u32, u32)>>,
) -> Ordering {
    if rules.marker {
        let o = (copy_marker(&a.name) as u8).cmp(&(copy_marker(&b.name) as u8));
        if o != Ordering::Equal {
            return o;
        }
    }
    if rules.short {
        let o = a.name.chars().count().cmp(&b.name.chars().count());
        if o != Ordering::Equal {
            return o;
        }
    }
    if rules.protect {
        let pa = dir_protected(&a.path, protected);
        let pb = dir_protected(&b.path, protected);
        // 受保护的优先保留：true 要排在 false 前面
        let o = pb.cmp(&pa);
        if o != Ordering::Equal {
            return o;
        }
    }
    if rules.pixels {
        let px = |f: &FileRow| dims.get(&f.path).copied().flatten().map(|(w, h)| w as u64 * h as u64);
        // 像素多的优先；尺寸未知（非图片 / 读头失败）让位给已知的，
        // 两边都未知就算打平，交给下一条规则。
        let o = match (px(a), px(b)) {
            (Some(x), Some(y)) => y.cmp(&x),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        };
        if o != Ordering::Equal {
            return o;
        }
    }
    if rules.older {
        let o = match (a.mtime, b.mtime) {
            (Some(x), Some(y)) => x.cmp(&y),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        };
        if o != Ordering::Equal {
            return o;
        }
    }
    Ordering::Equal
}

/// 前缀匹配：保护 `D:\Photos` 即覆盖其所有子目录。
pub fn dir_protected(path: &Path, protected: &HashSet<PathBuf>) -> bool {
    protected.iter().any(|d| path.starts_with(d))
}

impl AppState {
    /// 全库重算：规则先选出每组保留项，手动覆盖优先，保护区永不计入待删。
    ///
    /// 求值产物就是一个位图式的集合（`keep`），界面只读它，
    /// 所以规则切换是"一次扫描"，不是"逐项重绘"。
    pub fn recompute_keep(&mut self) {
        let mut keep = HashSet::new();
        for g in &self.groups {
            let best = best_index(&g.files, &self.rules, &self.protected, &self.dims);
            for (ix, f) in g.files.iter().enumerate() {
                let protected = dir_protected(&f.path, &self.protected);
                let value = self
                    .overrides
                    .get(&f.path)
                    .copied()
                    // 保护区是硬否决：无论如何都不进待删。
                    .map(|v| v || protected)
                    .unwrap_or(ix == best || protected);
                if value {
                    keep.insert(f.path.clone());
                }
            }
        }
        self.keep = keep;
    }

    pub fn is_kept(&self, path: &Path) -> bool {
        self.keep.contains(path)
    }

    pub fn is_protected(&self, path: &Path) -> bool {
        dir_protected(path, &self.protected)
    }

    pub fn count_overrides(&self) -> usize {
        self.overrides.len()
    }
}
