//! T1 → T4 的流水编排。**流式**：任何时刻界面都有东西可看。
//!
//! ```text
//! 枚举 ─(size)─► 前缀窗口 ─(size,prefix)─► 全量 BLAKE3 ─(size,full)─► 逐字节
//!   │                 │                        │                      │
//!   └ enumerated      └ candidate_group        └ resolve_group        └ resolve_group
//!     文件清单成型        边算边出候选组             按桶定案，顶替占位组
//! ```
//!
//! 每一级都只把"还有对手"的文件交给下一级，所以磁盘读取量随阶梯陡降。
//!
//! ## 为什么是流式而不是批处理
//!
//! 改造前每个阶段都要"全部跑完才汇报一次"：前缀阶段读完所有候选才把候选组
//! 一次性灌给界面，全量阶段读完才给最终结果。百万文件上用户盯着一根进度条，
//! 中途什么都看不到。现在三个出口都是"攒到一小批就报"：
//!
//! 1. [`ProgressSink::enumerated`]：枚举一结束就有文件清单与每台设备的统计；
//! 2. [`ProgressSink::candidate_group`]：前缀阶段每个桶一满 2 个文件就报一次，
//!    之后每翻一倍再报一次（百万文件的巨桶也只有 ~20 次上报）；
//! 3. [`ProgressSink::resolve_group`]：全量阶段**哪个桶的文件算完了就定案哪个桶**，
//!    不必等整个阶段结束。
//!
//! 每次上报都带"抽屉键"（大小 + 前缀哈希），应用层按它上插 / 顶替，
//! 所以结果是**持续补充**而不是整阶段替换；取消 / 暂停仍是文件粒度生效。
//!
//! ## 索引缓存
//!
//! 改造前索引只在全量阶段查，而默认是采样确认（根本没有全量阶段），于是命中恒为
//! 0、回写也永远是空的。现在**前缀阶段就查**：命中同窗口的前缀哈希就直接跳过读盘，
//! 顺带把全量哈希一起带下去（第二轮扫描基本只做 stat）。
//!
//! 命中的前提是"同一个文件"能对上号：键是 (归一化路径, 大小, 修改时间)，路径归一
//! 在存储层做（大小写 / 分隔符 / `\\?\` 前缀都归到同一行），否则换个写法重扫就全落空。
//! 见 `index.rs` 与 `solishadow-index` 的模块说明。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use rayon::prelude::*;

use crate::device::{Plan, RootPlan};
use crate::enumerate::{EnumMethod, Enumerated, enumerate_raw};
use crate::hash::{PrefixReader, files_equal, full_hash};
use crate::model::{
    Confirm, DeviceStat, DupGroup, FileEntry, FileKind, ProgressSink, ScanConfig, ScanReport,
    ScanStats, Stage,
};
use crate::naming;

/// 抽屉键：(文件大小, 前缀哈希)。同一轮里前缀窗口是统一的，所以这个键可比。
type Key = (u64, [u8; 32]);

/// 暂停：在文件粒度上原地等待，随时可继续，已算完的文件不丢。
fn wait_if_paused(sink: &dyn ProgressSink) {
    while sink.paused() && !sink.cancelled() {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

pub fn scan(roots: &[PathBuf], cfg: &ScanConfig, sink: &dyn ProgressSink) -> ScanReport {
    let mut stats = ScanStats::default();
    let mut plan = crate::device::plan(roots);
    // 采样窗口整轮统一：用户选了档位就用它，没选（0）才退回按介质自动。
    // 必须统一，否则同大小桶里不同长度的前缀哈希没法比较。
    if cfg.prefix_len > 0 {
        plan.prefix_len = cfg.prefix_len;
        for r in plan.roots.iter_mut() {
            r.prefix_len = cfg.prefix_len;
        }
    }
    stats.prefix_len = plan.prefix_len as u64;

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

    // **第一个流式出口**：文件清单已经在手上了，先给界面，不必等一个字节的内容。
    sink.enumerated(&stats, &devices);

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
    let cache_hits = AtomicU64::new(0);
    let cache_bytes = AtomicU64::new(0);
    sink.progress(Stage::Prefix, 0, prefix_total, 0);

    let mut parts = partition(&plan, candidates);
    // 按路径排序再读：同一批图片通常是连续写进盘的，按名字（= 写盘顺序）读能把
    // 机械盘 / U 盘上的随机寻道压成近似顺序读。哈希与顺序无关，结果不变。
    for part in parts.iter_mut() {
        part.sort_by(|a, b| a.path.cmp(&b.path));
    }

    let ledger = PrefixLedger::new();
    let cache = cfg.cache.clone();
    // 命中省下的量跟确认级别有关：采样档既没有全量阶段，省下的就只有窗口那一段。
    let sample_only = cfg.confirm == Confirm::Sample;
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for (dix, part) in parts.iter().enumerate() {
            let pool = pool_for(&plan.roots[dix]);
            let dev_read = &device_reads[dix];
            let ledger = &ledger;
            let cache = cache.as_ref();
            let prefix_bytes = &prefix_bytes;
            let read_errors = &read_errors;
            let prefix_done = &prefix_done;
            let cache_hits = &cache_hits;
            let cache_bytes = &cache_bytes;
            handles.push(scope.spawn(move || {
                // 每个 rayon 任务一块缓冲：百万文件规模下"每文件分配一次"也是成本。
                let work = || {
                    part.par_iter()
                        .map_init(
                            || PrefixReader::new(prefix_len),
                            |reader, f| -> Option<Hashed> {
                                wait_if_paused(sink);
                                if sink.cancelled() {
                                    return None;
                                }
                                // 先问索引：同一份文件（路径+大小+mtime）算过就不再读盘。
                                let hit = cache.and_then(|c| {
                                    c.lock()
                                        .ok()
                                        .and_then(|mut g| g.get(&f.path, f.size, f.mtime))
                                });
                                let out = match hit {
                                    Some(e) if e.prefix_len as usize == prefix_len => {
                                        // 窗口对得上：前缀哈希直接可用，一个字节都不读。
                                        //
                                        // 记账记的是**实际没读的字节**，不是整份文件大小：
                                        // 采样档只有前缀阶段，省下的是窗口（短文件则是全文）；
                                        // 全量档还要整份重读一遍，只有缓存里也带下了全量哈希
                                        // 才算省掉这份内容。按文件大小记会把它放大约百倍。
                                        cache_hits.fetch_add(1, Ordering::Relaxed);
                                        let saved = if sample_only || e.full.is_none() {
                                            f.size.min(prefix_len as u64)
                                        } else {
                                            f.size
                                        };
                                        cache_bytes.fetch_add(saved, Ordering::Relaxed);
                                        sink.file(FileKind::Candidate, &f.path, f.size);
                                        Hashed {
                                            entry: f.clone(),
                                            prefix: e.prefix,
                                            full: e.full,
                                            from_cache: true,
                                        }
                                    }
                                    other => {
                                        // 窗口对不上或没缓存：读一次窗口。若缓存里有
                                        // 全量哈希，仍然带下去，全量阶段就不用再读了。
                                        match reader.hash(&f.path) {
                                            Ok((h, n)) => {
                                                prefix_bytes.fetch_add(n, Ordering::Relaxed);
                                                dev_read.fetch_add(n, Ordering::Relaxed);
                                                let prefix = *h.as_bytes();
                                                if let Some(c) = cache {
                                                    if let Ok(mut g) = c.lock() {
                                                        g.put_prefix(
                                                            &f.path,
                                                            f.size,
                                                            f.mtime,
                                                            prefix_len,
                                                            prefix,
                                                        );
                                                    }
                                                }
                                                Hashed {
                                                    entry: f.clone(),
                                                    prefix,
                                                    full: other.and_then(|e| e.full),
                                                    from_cache: false,
                                                }
                                            }
                                            Err(_) => {
                                                read_errors.fetch_add(1, Ordering::Relaxed);
                                                sink.file(FileKind::Error, &f.path, f.size);
                                                // 每 128 个文件报一次进度：够密到
                                                // "看得见在动"，又不至于把 channel
                                                // 灌满。
                                                progress_tick(
                                                    sink,
                                                    &prefix_done,
                                                    &prefix_bytes,
                                                    prefix_total,
                                                );
                                                return None;
                                            }
                                        }
                                    }
                                };
                                // 候选组的增量出口就在桶里：谁把桶推到 2 / 4 / 8…
                                // 就谁报。
                                if let Some(files) = ledger.push(&out) {
                                    sink.candidate_group(out.entry.size, &out.prefix, &files);
                                }
                                let n =
                                    progress_tick(sink, &prefix_done, &prefix_bytes, prefix_total);
                                // 文件流水不该在哈希阶段整段安静：每 64 个取样报一个，
                                // 百万文件也不会把通道灌满。
                                if n % 64 == 0 {
                                    sink.file(
                                        FileKind::Candidate,
                                        &out.entry.path,
                                        out.entry.size,
                                    );
                                }
                                Some(out)
                            },
                        )
                        .flatten()
                        .for_each(|_| {})
                };
                match &pool {
                    Some(p) => p.install(work),
                    None => work(),
                }
            }));
        }
        for h in handles {
            // 结果已经在桶表里了（谁算完谁塞），这里只是等所有队列收尾。
            let _ = h.join();
        }
    });

    stats.prefix_bytes = prefix_bytes.load(Ordering::Relaxed);
    stats.read_errors += read_errors.load(Ordering::Relaxed);
    // 先落一次前缀阶段的读取量：中途停止时设备卡也有数字可看。
    for (ix, d) in devices.iter_mut().enumerate() {
        d.read = device_reads[ix].load(Ordering::Relaxed);
    }

    // 每个桶补一次最终名单：桶长的过程里只报过 2/4/8…，最后一次要准。
    ledger.flush(sink);
    let buckets = ledger.into_buckets();

    // ── 采样确认：前缀就是结论 ─────────────────────────────────────────
    if cfg.confirm == Confirm::Sample {
        let groups = resolve_all(&buckets, Confirm::Sample, sink);
        stats.cache_hits = cache_hits.load(Ordering::Relaxed);
        stats.cache_bytes = cache_bytes.load(Ordering::Relaxed);
        return report(groups, stats, en.images, devices, sink);
    }

    // ── T3 全量哈希 ────────────────────────────────────────────────────
    // 前缀窗口已经覆盖整个文件的（短文件）不必再读一遍：它的前缀哈希
    // 本来就是全量哈希。
    let mut exact: Vec<DupGroup> = Vec::new();
    let mut need_full: Vec<(Key, Hashed)> = Vec::new();
    let mut short_keys: Vec<(Key, Vec<Hashed>)> = Vec::new();
    for (key, files) in buckets {
        let (short, long): (Vec<Hashed>, Vec<Hashed>) = files
            .into_iter()
            .partition(|h| h.entry.size <= prefix_len as u64);
        if !short.is_empty() {
            short_keys.push((key, short));
        }
        for h in long {
            need_full.push((key, h));
        }
    }
    // 短文件桶直接定案：同桶同大小、前缀又覆盖了全文，内容必然一致。
    for (key, mut files) in short_keys {
        files.sort_by(|a, b| naming::rank(&a.entry, &b.entry));
        let g = DupGroup {
            size: key.0,
            hash: key.1,
            confidence: Confirm::Full,
            files: files.into_iter().map(|h| h.entry).collect(),
        };
        if g.files.len() >= 2 {
            sink.resolve_group(key.0, &key.1, std::slice::from_ref(&g));
            exact.push(g);
        }
    }

    if !need_full.is_empty() && !sink.cancelled() {
        sink.stage(Stage::Full, &format!("{} 个前缀相同", need_full.len()));
        let full_bytes = AtomicU64::new(0);
        let full_errors = AtomicU64::new(0);
        let full_done = AtomicU64::new(0);
        let full_total = need_full.len() as u64;
        sink.progress(Stage::Full, 0, full_total, 0);
        if cfg.confirm == Confirm::Byte {
            sink.stage(Stage::Verify, "逐组复核");
        }
        let verify_done = AtomicU64::new(0);

        // 全量阶段按"前缀桶"记账：某个桶的文件全算完了，这个桶立刻定案并上报，
        // 不必等整个阶段结束。桶一完成就从表里删掉，内存随进度释放。
        let table = FullTable::new(need_full);
        let resolved: Mutex<Vec<DupGroup>> = Mutex::new(Vec::new());
        let mut parts = partition_of(&plan, table.order.clone());
        for part in parts.iter_mut() {
            part.sort_by(|(_, a), (_, b)| a.entry.path.cmp(&b.entry.path));
        }
        std::thread::scope(|scope| {
            let mut handles = Vec::new();
            for (dix, part) in parts.iter().enumerate() {
                let pool = pool_for(&plan.roots[dix]);
                let dev_read = &device_reads[dix];
                let table = &table;
                let resolved = &resolved;
                let cache = cache.as_ref();
                let full_bytes = &full_bytes;
                let full_errors = &full_errors;
                let full_done = &full_done;
                let cache_hits = &cache_hits;
                let cache_bytes = &cache_bytes;
                let verify_done = &verify_done;
                let work = move || {
                    part.par_iter().for_each(|(key, h)| {
                        wait_if_paused(sink);
                        if sink.cancelled() {
                            return;
                        }
                        // 全量哈希：缓存里带下来的直接复用，连句柄都不用开。
                        let full = match h.full {
                            Some(full) => {
                                // 前缀阶段已经命中过就算过了，这里只补记"只省了全量"
                                // 的那种（前缀重读过、全量靠缓存）。
                                //
                                // 全量阶段是从头整份重读，所以省掉的是一整份文件；
                                // 不是 `大小 - 窗口`——那会把这一段读盘量记少一个窗口。
                                if !h.from_cache {
                                    cache_hits.fetch_add(1, Ordering::Relaxed);
                                    cache_bytes.fetch_add(h.entry.size, Ordering::Relaxed);
                                }
                                sink.file(FileKind::Candidate, &h.entry.path, h.entry.size);
                                full
                            }
                            None => match full_hash(&h.entry.path) {
                                Ok((fh, n)) => {
                                    full_bytes.fetch_add(n, Ordering::Relaxed);
                                    dev_read.fetch_add(n, Ordering::Relaxed);
                                    sink.file(FileKind::Candidate, &h.entry.path, h.entry.size);
                                    let fh = *fh.as_bytes();
                                    if let Some(c) = cache {
                                        if let Ok(mut g) = c.lock() {
                                            g.put_full(
                                                &h.entry.path,
                                                h.entry.size,
                                                h.entry.mtime,
                                                fh,
                                            );
                                        }
                                    }
                                    fh
                                }
                                Err(_) => {
                                    full_errors.fetch_add(1, Ordering::Relaxed);
                                    sink.file(FileKind::Error, &h.entry.path, h.entry.size);
                                    // 读失败也要把桶的账销掉，否则这个桶永远定不了案。
                                    settle_and_report(
                                        table, *key, h, [0u8; 32], true, resolved, sink, cfg,
                                        &verify_done, full_total,
                                    );
                                    full_progress(sink, &full_done, &full_bytes, full_total);
                                    return;
                                }
                            },
                        };
                        settle_and_report(
                            table, *key, h, full, false, resolved, sink, cfg, &verify_done,
                            full_total,
                        );
                        full_progress(sink, &full_done, &full_bytes, full_total);
                    });
                };
                handles.push(scope.spawn(move || match &pool {
                    Some(p) => p.install(work),
                    None => work(),
                }));
            }
            for h in handles {
                let _ = h.join();
            }
        });

        stats.full_bytes = full_bytes.load(Ordering::Relaxed);
        stats.read_errors += full_errors.load(Ordering::Relaxed);
        exact.extend(resolved.into_inner().unwrap());
    }

    stats.cache_hits = cache_hits.load(Ordering::Relaxed);
    stats.cache_bytes = cache_bytes.load(Ordering::Relaxed);
    for (ix, d) in devices.iter_mut().enumerate() {
        d.read = device_reads[ix].load(Ordering::Relaxed);
    }
    report(exact, stats, en.images, devices, sink)
}

fn progress_tick(
    sink: &dyn ProgressSink,
    done: &AtomicU64,
    bytes: &AtomicU64,
    total: u64,
) -> u64 {
    let n = done.fetch_add(1, Ordering::Relaxed) + 1;
    if n % 128 == 0 || n == total {
        sink.progress(Stage::Prefix, n, total, bytes.load(Ordering::Relaxed));
    }
    n
}

fn full_progress(sink: &dyn ProgressSink, done: &AtomicU64, bytes: &AtomicU64, total: u64) {
    let n = done.fetch_add(1, Ordering::Relaxed) + 1;
    if n % 64 == 0 || n == total {
        sink.progress(Stage::Full, n, total, bytes.load(Ordering::Relaxed));
    }
}

/// 一个桶定案：可选逐字节复核，然后上报并记账。
#[allow(clippy::too_many_arguments)]
fn settle_and_report(
    table: &FullTable,
    key: Key,
    h: &Hashed,
    full: [u8; 32],
    failed: bool,
    resolved: &Mutex<Vec<DupGroup>>,
    sink: &dyn ProgressSink,
    cfg: &ScanConfig,
    verify_done: &AtomicU64,
    verify_total: u64,
) {
    let Some(groups) = table.settle(key, h, full, failed) else {
        return;
    };
    // 「全量 + 逐字节」档：复核就在定案处做，所以界面看到的每一组都已经是复核过的，
    // 不会先冒出"可能重复"再被改写。
    let groups = if cfg.confirm == Confirm::Byte {
        verify(groups, sink, verify_done, verify_total)
    } else {
        groups
    };
    sink.resolve_group(key.0, &key.1, &groups);
    if let Ok(mut out) = resolved.lock() {
        out.extend(groups);
    }
}

// ── 前缀桶的增量记账 ────────────────────────────────────────────────────

/// 一个文件在前缀阶段结束时的全部已知信息。
#[derive(Clone)]
struct Hashed {
    entry: FileEntry,
    prefix: [u8; 32],
    /// 缓存里带下来的全量哈希：有它就不用再读整份文件
    full: Option<[u8; 32]>,
    /// 前缀哈希本身就是缓存给的（这个文件一个字节都没读）
    from_cache: bool,
}

/// 前缀阶段的一个桶。`emitted` 记住最后上报过的成员数，收尾时就不必重复上报。
#[derive(Default)]
struct PrefixBucket {
    files: Vec<Hashed>,
    emitted: usize,
}

/// 前缀阶段的共享桶表。多个线程往里塞，塞到"该报了"的时候由塞的那个人报。
struct PrefixLedger {
    buckets: Mutex<HashMap<Key, PrefixBucket>>,
}

impl PrefixLedger {
    fn new() -> Self {
        Self {
            buckets: Mutex::new(HashMap::new()),
        }
    }

    /// 塞一个，返回"该上报的名单"（不报就返回 None）。
    ///
    /// 只在桶满 2 个、以及之后每翻一倍时上报：百万文件的巨桶也只有约 20 次上报，
    /// 既不会把 channel 灌满，也不会让用户觉得"卡住了"。
    fn push(&self, h: &Hashed) -> Option<Vec<FileEntry>> {
        let mut map = self.buckets.lock().ok()?;
        let b = map.entry((h.entry.size, h.prefix)).or_default();
        b.files.push(h.clone());
        let n = b.files.len();
        // `1` 也是 2 的幂：必须显式排除，否则每个文件一进来就报一个"候选组 ×1"。
        if n >= 2 && (n == 2 || n.is_power_of_two()) {
            b.emitted = n;
            Some(b.files.iter().map(|h| h.entry.clone()).collect())
        } else {
            None
        }
    }

    /// 阶段收尾：只给"长过、但最后一批没报出去"的桶补一次，避免重复上报。
    fn flush(&self, sink: &dyn ProgressSink) {
        if let Ok(map) = self.buckets.lock() {
            for ((size, prefix), b) in map.iter() {
                if b.files.len() >= 2 && b.files.len() != b.emitted {
                    let list: Vec<FileEntry> = b.files.iter().map(|h| h.entry.clone()).collect();
                    sink.candidate_group(*size, prefix, &list);
                }
            }
        }
    }

    fn into_buckets(self) -> HashMap<Key, Vec<Hashed>> {
        self.buckets
            .into_inner()
            .unwrap_or_default()
            .into_iter()
            .map(|(k, b)| (k, b.files))
            .collect()
    }
}

// ── 全量阶段的桶表 ──────────────────────────────────────────────────────

/// 全量哈希的账：按前缀桶攒结果，桶满就定案。
struct FullTable {
    inner: Mutex<HashMap<Key, FullBucket>>,
    /// 送进来时的原始清单（供分设备 / 排序）
    order: Vec<(Key, Hashed)>,
}

struct FullBucket {
    size: u64,
    /// 还剩几个文件没算
    remaining: usize,
    /// 全量哈希 → 文件
    groups: HashMap<[u8; 32], Vec<FileEntry>>,
}

impl FullTable {
    fn new(items: Vec<(Key, Hashed)>) -> Self {
        let mut inner: HashMap<Key, FullBucket> = HashMap::new();
        let mut order = Vec::with_capacity(items.len());
        for (key, h) in items {
            let b = inner.entry(key).or_insert_with(|| FullBucket {
                size: h.entry.size,
                remaining: 0,
                groups: HashMap::new(),
            });
            b.remaining += 1;
            order.push((key, h));
        }
        Self {
            inner: Mutex::new(inner),
            order,
        }
    }

    /// 记一个结果；桶里最后一个文件落账时返回这个桶的精确组（空 = 全是假候选）。
    fn settle(&self, key: Key, h: &Hashed, full: [u8; 32], failed: bool) -> Option<Vec<DupGroup>> {
        let mut map = self.inner.lock().ok()?;
        let bucket = map.get_mut(&key)?;
        if !failed {
            bucket.groups.entry(full).or_default().push(h.entry.clone());
        }
        bucket.remaining = bucket.remaining.saturating_sub(1);
        if bucket.remaining > 0 {
            return None;
        }
        let done = map.remove(&key)?;
        Some(bucket_groups(done))
    }
}

/// 把一个桶的全量哈希结果变成"组"：单例不算重复，剩下的按建议保留顺序排好。
fn bucket_groups(mut b: FullBucket) -> Vec<DupGroup> {
    let size = b.size;
    let mut entries: Vec<(usize, [u8; 32], Vec<FileEntry>)> = b
        .groups
        .drain()
        .filter(|(_, v)| v.len() >= 2)
        .map(|(k, mut v)| {
            v.sort_by(naming::rank);
            (v.len(), k, v)
        })
        .collect();
    // 大组先出：用户最先想看到的是"省得多"的那些。
    entries.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    entries
        .into_iter()
        .map(|(_, hash, files)| DupGroup {
            size,
            hash,
            confidence: Confirm::Full,
            files,
        })
        .collect()
}

// ── 其它 ────────────────────────────────────────────────────────────────

/// 采样确认档：前缀桶直接就是结论。逐桶定案，界面同样是一条条补充进来的。
fn resolve_all(
    buckets: &HashMap<Key, Vec<Hashed>>,
    confidence: Confirm,
    sink: &dyn ProgressSink,
) -> Vec<DupGroup> {
    let mut out = Vec::new();
    // 大组先出：用户最先看到的是最值得处理的那些。
    let mut keys: Vec<(usize, Key)> = buckets
        .iter()
        .filter(|(_, v)| v.len() >= 2)
        .map(|(k, v)| (v.len(), *k))
        .collect();
    keys.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    for (_, key) in keys {
        let Some(files) = buckets.get(&key) else {
            continue;
        };
        let mut rows: Vec<FileEntry> = files.iter().map(|h| h.entry.clone()).collect();
        rows.sort_by(naming::rank);
        let g = DupGroup {
            size: key.0,
            hash: key.1,
            confidence,
            files: rows,
        };
        sink.resolve_group(key.0, &key.1, std::slice::from_ref(&g));
        out.push(g);
    }
    out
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

fn partition_of(plan: &Plan, files: Vec<(Key, Hashed)>) -> Vec<Vec<(Key, Hashed)>> {
    let mut parts: Vec<Vec<(Key, Hashed)>> = (0..plan.roots.len()).map(|_| Vec::new()).collect();
    if parts.is_empty() {
        parts.push(Vec::new());
    }
    for (k, f) in files {
        let ix = plan.index_of(&f.entry.path).min(parts.len() - 1);
        parts[ix].push((k, f));
    }
    parts
}

/// 逐字节复核：每组留第一个作基准，其余与之对比，不一致的单独成组（各自为政）。
fn verify(
    groups: Vec<DupGroup>,
    sink: &dyn ProgressSink,
    done: &AtomicU64,
    total: u64,
) -> Vec<DupGroup> {
    let mut out = Vec::new();
    for g in groups {
        wait_if_paused(sink);
        let mut rest: Vec<FileEntry> = Vec::new();
        let keeper = g.files[0].clone();
        for f in g.files.into_iter().skip(1) {
            match files_equal(&keeper.path, &f.path) {
                Ok(true) => rest.push(f),
                Ok(false) => {
                    // 哈希相同但字节不同：只可能是哈希碰撞或读到并发修改，按不同处理。
                    sink.file(FileKind::Error, &f.path, f.size);
                }
                Err(_) => {
                    sink.file(FileKind::Error, &f.path, f.size);
                }
            }
            let n = done.fetch_add(1, Ordering::Relaxed) + 1;
            if n % 64 == 0 || n == total {
                sink.progress(Stage::Verify, n, total, 0);
            }
        }
        if !rest.is_empty() {
            rest.insert(0, keeper);
            out.push(DupGroup {
                files: rest,
                ..g
            });
        }
    }
    out
}

fn report(
    mut groups: Vec<DupGroup>,
    mut stats: ScanStats,
    images: Vec<FileEntry>,
    devices: Vec<DeviceStat>,
    sink: &dyn ProgressSink,
) -> ScanReport {
    // 浪费空间大的先看：这是"先解决最值得解决的那一批"的默认顺序。
    groups.sort_by(|a, b| {
        b.wasted()
            .cmp(&a.wasted())
            .then_with(|| a.hash.cmp(&b.hash))
    });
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
