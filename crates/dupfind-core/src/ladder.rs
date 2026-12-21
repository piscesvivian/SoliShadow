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
//!
//! 读取按**设备**分队列（设计文档 §8.5）：每个扫描位置按介质拿到自己的并发数
//! （NVMe 16 / SATA 8 / HDD 2 / USB 1），各跑一个 rayon 线程池，互不抢占。
//! 慢盘不会因为"和 NVMe 共享一个全局池"把整轮拖成串行。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use rayon::prelude::*;

use crate::device::{Plan, RootPlan};
use crate::enumerate::{EnumMethod, Enumerated, enumerate_raw};
use crate::hash::{files_equal, full_hash, prefix_hash_len};
use crate::model::{
    Confirm, DeviceStat, DupGroup, FileEntry, FileKind, ProgressSink, ScanConfig, ScanReport,
    ScanStats, Stage,
};
use crate::naming;

type Key = (u64, [u8; 32]);

/// 暂停：在文件粒度上原地等待，随时可继续，已算完的文件不丢。
fn wait_if_paused(sink: &dyn ProgressSink) {
    while sink.paused() && !sink.cancelled() {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

pub fn scan(roots: &[PathBuf], cfg: &ScanConfig, sink: &dyn ProgressSink) -> ScanReport {
    let mut stats = ScanStats::default();
    let plan = crate::device::plan(roots);

    // ── T1 枚举 + 按大小分桶 ────────────────────────────────────────────
    sink.stage(Stage::Enumerate, &format!("{} 个位置", roots.len()));
    let mut en = Enumerated::empty();
    let mut all_mft = cfg.use_mft;
    // 每个位置的文件数 / 字节量：设备卡与设置页要按位置展示。
    let mut per_root: Vec<(u64, u64)> = Vec::with_capacity(roots.len());
    for root in roots {
        let direct = if cfg.use_mft {
            crate::volume::enumerate_mft(
                root,
                cfg.min_size,
                cfg.images_only,
                cfg.collect_images,
                sink,
            )
        } else {
            None
        };
        let one = match direct {
            Some(e) => e,
            None => {
                all_mft = false;
                enumerate_raw(
                    std::slice::from_ref(root),
                    cfg.min_size,
                    cfg.images_only,
                    cfg.collect_images,
                    cfg.follow_links,
                    sink,
                )
            }
        };
        per_root.push((one.files_seen, one.bytes_total));
        en.merge(one);
        if sink.cancelled() {
            break;
        }
    }
    // 所有位置合并之后才淘汰单例：两个位置各有一份同尺寸文件，合起来才是重复。
    en.finalize(sink);
    if all_mft && en.files_seen > 0 {
        en.method = EnumMethod::Mft;
    }
    stats.enum_method = en.method;
    if en.method == EnumMethod::Mft {
        sink.stage(
            Stage::Enumerate,
            &format!("NTFS 直读 · {} 个文件", en.files_seen),
        );
    }

    stats.files_seen = en.files_seen;
    stats.bytes_total = en.bytes_total;
    stats.skipped_small = en.skipped_small;
    stats.skipped_nonimage = en.skipped_nonimage;
    stats.unique = en.unique;
    stats.read_errors = en.errors;

    // 设备统计先建好，读取字节随阶段累加。
    let mut devices: Vec<DeviceStat> = plan
        .roots
        .iter()
        .enumerate()
        .map(|(ix, r)| {
            let (files, bytes) = per_root.get(ix).copied().unwrap_or((0, 0));
            DeviceStat {
                root: r.root.clone(),
                media: r.media,
                concurrency: r.concurrency,
                files,
                bytes,
                read: 0,
            }
        })
        .collect();
    let device_reads: Vec<AtomicU64> = plan.roots.iter().map(|_| AtomicU64::new(0)).collect();

    let candidates: Vec<FileEntry> = en.buckets.into_values().flatten().collect();
    stats.candidates = candidates.len() as u64;
    if candidates.is_empty() || sink.cancelled() {
        sink.done(&stats);
        return ScanReport {
            groups: vec![],
            stats,
            images: en.images,
            devices,
        };
    }

    // ── T2 前缀哈希（按设备分队列）────────────────────────────────────
    sink.stage(Stage::Prefix, &format!("{} 个候选", candidates.len()));
    let prefix_len = plan.prefix_len;
    let prefix_bytes = AtomicU64::new(0);
    let read_errors = AtomicU64::new(0);
    let prefix_done = AtomicU64::new(0);
    let prefix_total = candidates.len() as u64;
    sink.progress(Stage::Prefix, 0, prefix_total, 0);

    let mut parts = partition(&plan, candidates);
    // 按路径排序再读：同一批图片通常是连续写进盘的，按名字（= 写盘顺序）读能把
    // 机械盘 / U 盘上的随机寻道压成近似顺序读。哈希与顺序无关，结果不变。
    for part in parts.iter_mut() {
        part.sort_by(|a, b| a.path.cmp(&b.path));
    }
    let mut prefixed: Vec<(u64, [u8; 32], FileEntry)> = Vec::new();
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for (dix, part) in parts.iter().enumerate() {
            let pool = pool_for(&plan.roots[dix]);
            let dev_read = &device_reads[dix];
            // 计数器借出去而不是移进闭包：`move` 只会搬走引用本身。
            let prefix_bytes = &prefix_bytes;
            let read_errors = &read_errors;
            let prefix_done = &prefix_done;
            handles.push(scope.spawn(move || {
                let work = || {
                    part.par_iter()
                        .filter_map(|f| {
                            wait_if_paused(sink);
                            if sink.cancelled() {
                                return None;
                            }
                            let out = match prefix_hash_len(&f.path, prefix_len) {
                                Ok((h, n)) => {
                                    prefix_bytes.fetch_add(n, Ordering::Relaxed);
                                    dev_read.fetch_add(n, Ordering::Relaxed);
                                    Some((f.size, *h.as_bytes(), f.clone()))
                                }
                                Err(_) => {
                                    read_errors.fetch_add(1, Ordering::Relaxed);
                                    sink.file(FileKind::Error, &f.path, f.size);
                                    None
                                }
                            };
                            // 每 128 个文件报一次进度：够密到"看得见在动"，又不至于把 channel 灌满。
                            let done = prefix_done.fetch_add(1, Ordering::Relaxed) + 1;
                            if done % 128 == 0 || done == prefix_total {
                                sink.progress(
                                    Stage::Prefix,
                                    done,
                                    prefix_total,
                                    prefix_bytes.load(Ordering::Relaxed),
                                );
                            }
                            out
                        })
                        .collect::<Vec<_>>()
                };
                match &pool {
                    Some(p) => p.install(work),
                    None => work(),
                }
            }));
        }
        for h in handles {
            if let Ok(v) = h.join() {
                prefixed.extend(v);
            }
        }
    });

    stats.prefix_bytes = prefix_bytes.load(Ordering::Relaxed);
    stats.read_errors += read_errors.load(Ordering::Relaxed);
    // 先落一次前缀阶段的读取量：中途停止时设备卡也有数字可看。
    for (ix, d) in devices.iter_mut().enumerate() {
        d.read = device_reads[ix].load(Ordering::Relaxed);
    }

    let mut by_prefix = bucketize(prefixed);

    // 前缀阶段就有结论的组先报出去：全量阶段可能是几分钟，用户不该干等。
    // 组内先按"谁是原件"排好序，界面默认保留项才不会在收尾时突然换一份。
    for ((size, _), files) in by_prefix.iter_mut() {
        files.sort_by(naming::rank);
        sink.provisional(*size, files);
    }

    if cfg.confirm == Confirm::Sample {
        let groups = finish(by_prefix.into_values(), Confirm::Sample, sink);
        return report(groups, stats, en.images, devices, sink);
    }

    // 前缀阶段已经读到文件尾的（≤ 前缀窗口）不必再读一遍全量。
    let (need_full, already): (Vec<FileEntry>, Vec<FileEntry>) = by_prefix
        .into_values()
        .flat_map(|v| v.into_iter())
        .partition(|f| f.size > prefix_len as u64);

    let mut exact: Vec<Vec<FileEntry>> = Vec::new();
    stats.full_bytes = 0;
    if sink.cancelled() {
        return report(vec![], stats, en.images, devices, sink);
    }
    if !need_full.is_empty() {
        sink.stage(Stage::Full, &format!("{} 个前缀相同", need_full.len()));
        let full_bytes = AtomicU64::new(0);
        let full_errors = AtomicU64::new(0);
        let cache_hits = AtomicU64::new(0);
        let cache_bytes = AtomicU64::new(0);
        let full_done = AtomicU64::new(0);
        let full_total = need_full.len() as u64;
        sink.progress(Stage::Full, 0, full_total, 0);

        let mut parts = partition(&plan, need_full);
        // 同前缀阶段：慢盘上顺序读比随机读快一个数量级。
        for part in parts.iter_mut() {
            part.sort_by(|a, b| a.path.cmp(&b.path));
        }
        let mut hashed: Vec<(u64, [u8; 32], FileEntry)> = Vec::new();
        std::thread::scope(|scope| {
            let mut handles = Vec::new();
            for (dix, part) in parts.iter().enumerate() {
                let pool = pool_for(&plan.roots[dix]);
                let dev_read = &device_reads[dix];
                // 同样借引用：`move` 闭包不能把计数器整体搬走。
                let full_bytes = &full_bytes;
                let full_errors = &full_errors;
                let cache_hits = &cache_hits;
                let cache_bytes = &cache_bytes;
                let full_done = &full_done;
                handles.push(scope.spawn(move || {
                    let work = || {
                        part.par_iter()
                            .filter_map(|f| {
                                wait_if_paused(sink);
                                if sink.cancelled() {
                                    return None;
                                }
                                // 先问索引：同一份文件（路径+大小+mtime）算过一次就不再读盘。
                                let cached = cfg.cache.as_ref().and_then(|c| {
                                    c.lock()
                                        .ok()
                                        .and_then(|mut g| g.get(&f.path, f.size, f.mtime))
                                });
                                let out = if let Some(h) = cached {
                                    cache_hits.fetch_add(1, Ordering::Relaxed);
                                    cache_bytes.fetch_add(f.size, Ordering::Relaxed);
                                    sink.file(FileKind::Candidate, &f.path, f.size);
                                    Some((f.size, h, f.clone()))
                                } else {
                                    match full_hash(&f.path) {
                                        Ok((h, n)) => {
                                            full_bytes.fetch_add(n, Ordering::Relaxed);
                                            dev_read.fetch_add(n, Ordering::Relaxed);
                                            // 每个真正参与全量校验的文件都进流水，用户才看得到"现在在读谁"。
                                            sink.file(FileKind::Candidate, &f.path, f.size);
                                            if let Some(c) = cfg.cache.as_ref() {
                                                if let Ok(mut g) = c.lock() {
                                                    g.put(&f.path, f.size, f.mtime, *h.as_bytes());
                                                }
                                            }
                                            Some((f.size, *h.as_bytes(), f.clone()))
                                        }
                                        Err(_) => {
                                            full_errors.fetch_add(1, Ordering::Relaxed);
                                            sink.file(FileKind::Error, &f.path, f.size);
                                            None
                                        }
                                    }
                                };
                                let done = full_done.fetch_add(1, Ordering::Relaxed) + 1;
                                if done % 64 == 0 || done == full_total {
                                    sink.progress(
                                        Stage::Full,
                                        done,
                                        full_total,
                                        full_bytes.load(Ordering::Relaxed),
                                    );
                                }
                                out
                            })
                            .collect::<Vec<_>>()
                    };
                    match &pool {
                        Some(p) => p.install(work),
                        None => work(),
                    }
                }));
            }
            for h in handles {
                if let Ok(v) = h.join() {
                    hashed.extend(v);
                }
            }
        });

        stats.full_bytes = full_bytes.load(Ordering::Relaxed);
        stats.cache_hits = cache_hits.load(Ordering::Relaxed);
        stats.cache_bytes = cache_bytes.load(Ordering::Relaxed);
        stats.read_errors += full_errors.load(Ordering::Relaxed);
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

    for (ix, d) in devices.iter_mut().enumerate() {
        d.read = device_reads[ix].load(Ordering::Relaxed);
    }
    let groups = finish(exact, cfg.confirm, sink);
    report(groups, stats, en.images, devices, sink)
}

/// 按扫描位置把候选分到各设备队列。`Plan::index_of` 取最长前缀。
fn partition(plan: &Plan, files: Vec<FileEntry>) -> Vec<Vec<FileEntry>> {
    let mut parts: Vec<Vec<FileEntry>> = (0..plan.roots.len()).map(|_| Vec::new()).collect();
    if parts.is_empty() {
        parts.push(Vec::new());
    }
    for f in files {
        let ix = plan.index_of(&f.path).min(parts.len() - 1);
        parts[ix].push(f);
    }
    parts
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
    let total = groups.len() as u64;
    for (ix, g) in groups.into_iter().enumerate() {
        wait_if_paused(sink);
        if ix % 32 == 0 {
            sink.progress(Stage::Verify, ix as u64, total, 0);
        }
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

fn report(
    groups: Vec<DupGroup>,
    mut stats: ScanStats,
    images: Vec<FileEntry>,
    devices: Vec<DeviceStat>,
    sink: &dyn ProgressSink,
) -> ScanReport {
    stats.groups = groups.len() as u64;
    stats.wasted_bytes = groups.iter().map(|g| g.wasted()).sum();
    sink.done(&stats);
    ScanReport {
        groups,
        stats,
        images,
        devices,
    }
}

/// 给某个位置建线程池：并发数来自介质策略。
///
/// 建池失败（极端环境线程不够）就返回 None，调用方退回当前线程的全局池。
/// 这样"调度降级"永远不会让扫描失败。
pub(crate) fn pool_for(plan: &RootPlan) -> Option<rayon::ThreadPool> {
    let n = plan.concurrency.max(1);
    rayon::ThreadPoolBuilder::new().num_threads(n).build().ok()
}
