//! 前缀窗口的"判别力"：拿 `manifest.json` 当标准答案，算每个窗口的
//! **候选量（要多读多少）** 与 **假候选（白读多少）**。
//!
//! 一次遍历完成所有窗口的测量：头 64 KiB 只读一遍，然后在内存里对
//! 4/8/16/32/64 KiB 各切一刀算哈希。这样窗口之间比较的是"同一份字节的
//! 不同切法"，不是"多次冷读之间的抖动"。

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::dataset::{Class, Manifest};

/// 要比较的窗口（字节）。64 KiB 是改造前的默认值。
pub const WINDOWS: [usize; 5] = [4 * 1024, 8 * 1024, 16 * 1024, 32 * 1024, 64 * 1024];

#[derive(Clone, Debug, Default)]
pub struct Quality {
    pub window: u64,
    pub files: u64,
    /// 落在"同 (大小, 前缀) 桶里 ≥2 个文件"的文件数 —— 这些要继续往后走
    pub candidate_files: u64,
    /// 其中大小超过窗口、必须全量读的
    pub full_read_files: u64,
    /// 这些文件的全量读取量（= 假候选的代价）
    pub full_read_bytes: u64,
    /// 真重复对总数（标准答案）
    pub true_pairs: u64,
    /// 前缀就把它们放进同一个桶的真重复对
    pub true_pairs_kept: u64,
    /// 同桶对总数（= 前缀给出的候选对）
    pub candidate_pairs: u64,
    /// 同桶但内容不同的对（假候选）
    pub false_pairs: u64,
}

impl Quality {
    /// 召回：真重复对里有多少被前缀放进了同桶（哈希不该有漏判）
    pub fn recall(&self) -> f64 {
        if self.true_pairs == 0 {
            1.
        } else {
            self.true_pairs_kept as f64 / self.true_pairs as f64
        }
    }

    /// 精确率：同桶对里有多少是真的（1 - 假候选率）
    pub fn precision(&self) -> f64 {
        if self.candidate_pairs == 0 {
            1.
        } else {
            (self.candidate_pairs - self.false_pairs) as f64 / self.candidate_pairs as f64
        }
    }
}

/// 一次遍历，产出所有窗口的 `Quality`。
pub fn measure(root: &Path, man: &Manifest) -> Vec<Quality> {
    let mut out: Vec<Quality> = WINDOWS
        .iter()
        .map(|w| Quality {
            window: *w as u64,
            ..Default::default()
        })
        .collect();

    // (size, prefix_hash) -> 每个文件的 (group, class)
    let mut buckets: Vec<HashMap<(u64, u128), Vec<(Option<u32>, Class)>>> =
        (0..WINDOWS.len()).map(|_| HashMap::new()).collect();

    let mut buf = vec![0u8; WINDOWS[WINDOWS.len() - 1]];
    let mut total_true_pairs = 0u64;

    for rec in &man.files {
        let path: PathBuf = man.full(root, rec);
        let Ok(mut f) = std::fs::File::open(&path) else {
            continue;
        };
        let mut filled = 0;
        while filled < buf.len() {
            match f.read(&mut buf[filled..]) {
                Ok(0) => break,
                Ok(n) => filled += n,
                Err(_) => break,
            }
        }
        for (ix, w) in WINDOWS.iter().enumerate() {
            let take = (*w).min(filled);
            let h = xxhash_rust::xxh3::xxh3_128(&buf[..take]);
            buckets[ix]
                .entry((rec.size, h))
                .or_default()
                .push((rec.group, rec.class));
        }
    }

    // 标准答案：每组里 base 与 copy 是同尺寸同内容的一对
    let mut groups: HashMap<u32, u64> = HashMap::new();
    for rec in &man.files {
        if rec.class == Class::Copy {
            if let Some(g) = rec.group {
                let n = groups.entry(g).or_insert(0);
                *n += 1;
            }
        }
    }
    for n in groups.values() {
        // 一组里有 n 份逐字节相同的文件 → C(n,2) 个真重复对
        total_true_pairs += n * (n.saturating_sub(1)) / 2;
    }

    for (ix, w) in WINDOWS.iter().enumerate() {
        let mut q = Quality {
            window: *w as u64,
            true_pairs: total_true_pairs,
            ..Default::default()
        };
        for ((size, _), members) in &buckets[ix] {
            q.files += members.len() as u64;
            if members.len() < 2 {
                continue;
            }
            q.candidate_files += members.len() as u64;
            let n = members.len() as u64;
            q.candidate_pairs += n * (n - 1) / 2;
            // 桶内的真重复对：同组、且两边都是 Copy
            let mut by_group: HashMap<u32, u64> = HashMap::new();
            for (g, c) in members {
                if *c == Class::Copy {
                    if let Some(g) = g {
                        *by_group.entry(*g).or_insert(0) += 1;
                    }
                }
            }
            let mut kept = 0u64;
            for k in by_group.values() {
                kept += k * (k.saturating_sub(1)) / 2;
            }
            q.true_pairs_kept += kept;
            q.false_pairs += (n * (n - 1) / 2) - kept;
            if *size > *w as u64 {
                q.full_read_files += n;
                q.full_read_bytes += n * size;
            }
        }
        out[ix] = q;
    }
    out
}
