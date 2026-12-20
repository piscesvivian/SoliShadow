//! T1 → T4 的流水编排。
//!
//! ```text
//! 枚举 ─(size)─► 前缀 64 KiB ─(size,prefix)─► 全量 BLAKE3 ─(size,full)─► 逐字节
//!   无对手直接淘汰        单例直接淘汰           单例直接淘汰        仅 Confirm::Byte
//! ```
//!
//! 每一级都只把"还有对手"的文件交给下一级，所以磁盘读取量随阶梯陡降。
//! 100 万文件里 60% 是重复的情况下，前缀阶段读约 38 GB，全量阶段只剩 2 TB 里那些
//! 前缀真的撞上的部分 —— 见设计文档 §8.4。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use rayon::prelude::*;

use crate::enumerate::enumerate;
use crate::hash::{PREFIX_LEN, files_equal, full_hash, prefix_hash};
use crate::model::{
    Confirm, DupGroup, FileEntry, FileKind, ProgressSink, ScanConfig, ScanReport, ScanStats, Stage,
};
use crate::naming;

type Key = (u64, [u8; 32]);

pub fn scan(roots: &[PathBuf], cfg: &ScanConfig, sink: &dyn ProgressSink) -> ScanReport {
    let mut stats = ScanStats::default();

    // ── T1 枚举 + 按大小分桶 ────────────────────────────────────────────
    sink.stage(Stage::Enumerate, &format!("{} 个位置", roots.len()));
    let en = enumerate(roots, cfg.min_size, cfg.follow_links, sink);
    stats.files_seen = en.files_seen;
    stats.bytes_total = en.bytes_total;
    stats.skipped_small = en.skipped_small;
    stats.unique = en.unique;
    stats.read_errors = en.errors;

    let candidates: Vec<FileEntry> = en.buckets.into_values().flatten().collect();
    stats.candidates = candidates.len() as u64;
    if candidates.is_empty() || sink.cancelled() {
        sink.done(&stats);
        return ScanReport {
            groups: vec![],
            stats,
        };
    }

    // ── T2 前缀哈希 ────────────────────────────────────────────────────
    sink.stage(Stage::Prefix, &format!("{} 个候选", candidates.len()));
    let prefix_bytes = AtomicU64::new(0);
    let read_errors = AtomicU64::new(0);
    let prefixed: Vec<(u64, [u8; 32], FileEntry)> = candidates
        .par_iter()
        .filter_map(|f| match prefix_hash(&f.path) {
            Ok((h, n)) => {
                prefix_bytes.fetch_add(n, Ordering::Relaxed);
                Some((f.size, *h.as_bytes(), f.clone()))
            }
            Err(_) => {
                read_errors.fetch_add(1, Ordering::Relaxed);
                sink.file(FileKind::Error, &f.path, f.size);
                None
            }
        })
        .collect();
    stats.prefix_bytes = prefix_bytes.load(Ordering::Relaxed);
    stats.read_errors += read_errors.load(Ordering::Relaxed);

    let by_prefix = bucketize(prefixed);

    // 前缀阶段就有结论的组先报出去：全量阶段可能是几分钟，用户不该干等。
    for ((size, _), files) in by_prefix.iter() {
        sink.provisional(*size, files);
    }

    if cfg.confirm == Confirm::Sample {
        let groups = finish(by_prefix.into_values(), Confirm::Sample, sink);
        return report(groups, stats, sink);
    }

    // 前缀阶段已经读到文件尾的（≤64 KiB）不必再读一遍全量。
    let (need_full, already): (Vec<FileEntry>, Vec<FileEntry>) = by_prefix
        .into_values()
        .flat_map(|v| v.into_iter())
        .partition(|f| f.size > PREFIX_LEN as u64);

    let mut exact: Vec<Vec<FileEntry>> = Vec::new();
    stats.full_bytes = 0;
    if sink.cancelled() {
        return report(vec![], stats, sink);
    }
    if !need_full.is_empty() {
        sink.stage(Stage::Full, &format!("{} 个前缀相同", need_full.len()));
        let full_bytes = AtomicU64::new(0);
        let read_errors = AtomicU64::new(0);
        let cache_hits = AtomicU64::new(0);
        let hashed: Vec<(u64, [u8; 32], FileEntry)> = need_full
            .par_iter()
            .filter_map(|f| {
                // 先问索引：同一份文件（路径+大小+mtime）算过一次就不再读盘。
                let cached = cfg.cache.as_ref().and_then(|c| {
                    c.lock()
                        .ok()
                        .and_then(|mut g| g.get(&f.path, f.size, f.mtime))
                });
                if let Some(h) = cached {
                    cache_hits.fetch_add(1, Ordering::Relaxed);
                    sink.file(FileKind::Candidate, &f.path, f.size);
                    return Some((f.size, h, f.clone()));
                }
                match full_hash(&f.path) {
                    Ok((h, n)) => {
                        full_bytes.fetch_add(n, Ordering::Relaxed);
                        if let Some(c) = cfg.cache.as_ref() {
                            if let Ok(mut g) = c.lock() {
                                g.put(&f.path, f.size, f.mtime, *h.as_bytes());
                            }
                        }
                        Some((f.size, *h.as_bytes(), f.clone()))
                    }
                    Err(_) => {
                        read_errors.fetch_add(1, Ordering::Relaxed);
                        sink.file(FileKind::Error, &f.path, f.size);
                        None
                    }
                }
            })
            .collect();
        stats.full_bytes = full_bytes.load(Ordering::Relaxed);
        stats.cache_hits = cache_hits.load(Ordering::Relaxed);
        stats.read_errors += read_errors.load(Ordering::Relaxed);
        exact.extend(bucketize(hashed).into_values());
    }

    // 短文件按"大小 → 全量"重新归并，避免与长文件混在一起。
    let mut short: Vec<FileEntry> = already;
    if !short.is_empty() {
        short.sort_by_key(|f| f.size);
        let mut i = 0;
        while i < short.len() {
            let mut j = i + 1;
            while j < short.len() && short[j].size == short[i].size {
                j += 1;
            }
            if j - i >= 2 {
                exact.push(short[i..j].to_vec());
            }
            i = j;
        }
    }

    if cfg.confirm == Confirm::Byte {
        sink.stage(Stage::Verify, &format!("{} 组", exact.len()));
        exact = verify(exact, sink);
    }

    let groups = finish(exact, cfg.confirm, sink);
    report(groups, stats, sink)
}

fn bucketize(items: Vec<(u64, [u8; 32], FileEntry)>) -> HashMap<Key, Vec<FileEntry>> {
    let mut map: HashMap<Key, Vec<FileEntry>> = HashMap::new();
    for (size, h, f) in items {
        map.entry((size, h)).or_default().push(f);
    }
    map.retain(|_, v| v.len() >= 2);
    map
}

/// 逐字节复核：每组留第一个作基准，其余与之对比，不一致的单独成组（各自为政）。
fn verify(groups: Vec<Vec<FileEntry>>, sink: &dyn ProgressSink) -> Vec<Vec<FileEntry>> {
    let mut out = Vec::new();
    for g in groups {
        let mut rest: Vec<FileEntry> = Vec::new();
        let keeper = g[0].clone();
        for f in g.into_iter().skip(1) {
            match files_equal(&keeper.path, &f.path) {
                Ok(true) => rest.push(f),
                Ok(false) => {
                    // 哈希相同但字节不同：只可能是哈希碰撞或读到并发修改，按不同处理。
                    sink.file(FileKind::Error, &f.path, f.size);
                    out.push(vec![f]);
                }
                Err(_) => {
                    sink.file(FileKind::Error, &f.path, f.size);
                }
            }
        }
        if !rest.is_empty() {
            rest.insert(0, keeper);
            out.push(rest);
        }
    }
    out
}

/// 排序组内文件（第一项＝建议保留），生成最终的组列表并上报。
fn finish(
    groups: impl IntoIterator<Item = Vec<FileEntry>>,
    confidence: Confirm,
    sink: &dyn ProgressSink,
) -> Vec<DupGroup> {
    let mut out: Vec<DupGroup> = Vec::new();
    for mut files in groups {
        if files.len() < 2 {
            continue;
        }
        files.sort_by(naming::rank);
        // 名字层面完全同质（同大小、同前缀）的组，用大小 + 首项路径哈希出一个稳定 id 字段，
        // 让 UI 在不同次扫描之间能对上"同一组"。
        let size = files[0].size;
        let hash = group_hash(&files);
        sink.group(size, files.len(), &hash);
        out.push(DupGroup {
            size,
            hash,
            confidence,
            files,
        });
    }
    // 浪费空间大的先看：这是"先解决最值得解决的那一批"的默认顺序。
    out.sort_by(|a, b| {
        b.wasted()
            .cmp(&a.wasted())
            .then_with(|| a.hash.cmp(&b.hash))
    });
    out
}

fn group_hash(files: &[FileEntry]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(&files[0].size.to_le_bytes());
    for f in files {
        h.update(f.path.to_string_lossy().as_bytes());
        h.update(b"\0");
    }
    *h.finalize().as_bytes()
}

fn report(groups: Vec<DupGroup>, mut stats: ScanStats, sink: &dyn ProgressSink) -> ScanReport {
    stats.groups = groups.len() as u64;
    stats.wasted_bytes = groups.iter().map(|g| g.wasted()).sum();
    sink.done(&stats);
    ScanReport { groups, stats }
}
