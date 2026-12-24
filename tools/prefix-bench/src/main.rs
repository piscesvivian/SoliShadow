//! 前缀读取策略基准：**"64 KiB 前缀是不是最优"必须用数据回答，不能拍脑袋。**
//!
//! 用法（在仓库根目录）：
//!
//! ```text
//! # 1. 造数据集（同一份数据可以在三块盘上复用）
//! cargo run --release --manifest-path tools/prefix-bench/Cargo.toml -- \
//!     gen --dir D:\pb-data --groups 1500 --unique 1500 --size 131072
//!
//! # 2. 在目标盘上把数据放好（或直接在目标盘上 gen），跑全部策略
//! cargo run --release --manifest-path tools/prefix-bench/Cargo.toml -- \
//!     run --dir D:\pb-data --repeat 3 --out docs/scan-perf/nvme.json
//! ```
//!
//! 每个策略都量同一组文件、同一顺序：**每文件 I/O 次数 / 逻辑字节 / 设备字节 /
//! 墙钟 / 其中哈希耗时**。判别力（命中率）由 `manifest.json` 算标准答案。
//!
//! 三个子命令：
//!   gen          造数据集 + manifest
//!   run          全部策略各跑 repeat 遍
//!   probe-media  只打印介质识别结果（确认这份数据到底落在哪种盘上）

mod dataset;
mod probe;
mod quality;
mod winprobe;

use std::path::{Path, PathBuf};
use std::time::Instant;

use dataset::{GenSpec, Manifest, Rec};
use probe::{Algo, Run, Strategy};

fn main() {
    if let Err(msg) = real_main() {
        eprintln!("prefix-bench: {msg}");
        std::process::exit(2);
    }
}

fn real_main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("");
    let flags = Flags::parse(&args[1..])?;
    match cmd {
        "gen" => cmd_gen(&flags),
        "run" => cmd_run(&flags),
        "probe-media" => cmd_probe_media(&flags),
        other => Err(format!(
            "未知子命令 {other:?}\n用法: prefix-bench gen|run|probe-media --dir <路径>"
        )),
    }
}

// ── 参数 ──────────────────────────────────────────────────────────────────

struct Flags {
    map: std::collections::HashMap<String, String>,
}

impl Flags {
    fn parse(args: &[String]) -> Result<Self, String> {
        let mut map = std::collections::HashMap::new();
        let mut it = args.iter();
        while let Some(a) = it.next() {
            if let Some(rest) = a.strip_prefix("--") {
                match rest.split_once('=') {
                    Some((k, v)) => {
                        map.insert(k.to_string(), v.to_string());
                    }
                    None => {
                        // 允许 `--raw` 这种没有值的开关：下一个 token 是选项就当作 "1"。
                        let v = match it.clone().next() {
                            Some(next) if !next.starts_with("--") => it.next().unwrap().clone(),
                            _ => "1".to_string(),
                        };
                        map.insert(rest.to_string(), v);
                    }
                }
            }
        }
        Ok(Self { map })
    }

    fn dir(&self) -> Result<PathBuf, String> {
        self.map
            .get("dir")
            .map(PathBuf::from)
            .ok_or_else(|| "缺少 --dir".to_string())
    }

    fn num(&self, k: &str, dflt: u64) -> u64 {
        self.map
            .get(k)
            .and_then(|v| v.parse().ok())
            .unwrap_or(dflt)
    }

    fn string(&self, k: &str) -> Option<&str> {
        self.map.get(k).map(String::as_str)
    }
}

// ── gen ───────────────────────────────────────────────────────────────────

fn cmd_gen(f: &Flags) -> Result<(), String> {
    let dir = f.dir()?;
    let spec = GenSpec {
        dir: dir.clone(),
        groups: f.num("groups", 1500) as u32,
        unique: f.num("unique", 1500) as u32,
        size: f.num("size", 128 * 1024),
        seed: f.num("seed", 20261221),
    };
    let t = Instant::now();
    let man = dataset::generate(&spec).map_err(|e| format!("造数据失败：{e}"))?;
    let bytes: u64 = man.files.iter().map(|r| r.size).sum();
    write_manifest(&dir, &man)?;
    println!(
        "== 生成 {} 个文件 / {} 于 {}（{:.1}s，seed={}）",
        man.files.len(),
        human(bytes),
        dir.display(),
        t.elapsed().as_secs_f64(),
        spec.seed
    );
    Ok(())
}

fn manifest_path(dir: &Path) -> PathBuf {
    dir.join("manifest.json")
}

fn write_manifest(dir: &Path, man: &Manifest) -> Result<(), String> {
    let rows: Vec<serde_json::Value> = man
        .files
        .iter()
        .map(|r| {
            serde_json::json!({
                "rel": r.rel,
                "size": r.size,
                "class": r.class.label(),
                "group": r.group,
            })
        })
        .collect();
    let body = serde_json::json!({ "seed": man.seed, "files": rows });
    std::fs::write(
        manifest_path(dir),
        serde_json::to_vec_pretty(&body).unwrap(),
    )
    .map_err(|e| format!("写 manifest 失败：{e}"))
}

fn read_manifest(dir: &Path) -> Result<Manifest, String> {
    let raw = std::fs::read(manifest_path(dir))
        .map_err(|e| format!("读不到 manifest.json（先跑 gen）：{e}"))?;
    let v: serde_json::Value = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
    let mut files = Vec::new();
    for row in v["files"].as_array().ok_or("manifest 缺少 files")? {
        let class = match row["class"].as_str().unwrap_or("unique") {
            "copy" => dataset::Class::Copy,
            "near" => dataset::Class::Near,
            _ => dataset::Class::Unique,
        };
        files.push(Rec {
            rel: row["rel"].as_str().unwrap_or_default().to_string(),
            size: row["size"].as_u64().unwrap_or(0),
            class,
            group: row["group"].as_u64().map(|g| g as u32),
        });
    }
    Ok(Manifest {
        seed: v["seed"].as_u64().unwrap_or(0),
        files,
    })
}

/// 没有 manifest 时直接扫真实目录：**只读，不写任何东西**。
///
/// 这种情况下没有"标准答案"，所以只报吞吐与 I/O，不报判别力 ——
/// 拿别的目录的真值去算这套数据的命中率才是真的编数据。
fn scan_dir(dir: &Path) -> Result<Manifest, String> {
    fn walk(dir: &Path, root: &Path, out: &mut Vec<Rec>, depth: usize) {
        if depth > 32 {
            return;
        }
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            let Ok(md) = e.metadata() else { continue };
            if md.is_dir() {
                walk(&p, root, out, depth + 1);
            } else if md.is_file() {
                let Ok(rel) = p.strip_prefix(root) else {
                    continue;
                };
                out.push(Rec {
                    rel: rel.to_string_lossy().replace('\\', "/"),
                    size: md.len(),
                    class: dataset::Class::Unique,
                    group: None,
                });
            }
        }
    }
    let mut files = Vec::new();
    walk(dir, dir, &mut files, 0);
    if files.is_empty() {
        return Err(format!("{} 里没有文件", dir.display()));
    }
    Ok(Manifest { seed: 0, files })
}

// ── run ───────────────────────────────────────────────────────────────────

fn cmd_run(f: &Flags) -> Result<(), String> {
    let dir = f.dir()?;
    // 有 manifest 才谈得上"命中率"：那是拿标准答案算的。没有就只测吞吐与 I/O。
    let truth = read_manifest(&dir).ok();
    let man = match &truth {
        Some(m) => m.clone(),
        None => scan_dir(&dir)?,
    };
    let repeat = f.num("repeat", 1).max(1);
    let label = f.string("label").unwrap_or("").to_string();

    // 与产品一致的顺序：按路径排序后再读（`ladder.rs` 就是这么做的）。
    let mut recs = man.files.clone();
    recs.sort_by(|a, b| a.rel.cmp(&b.rel));
    let paths: Vec<PathBuf> = recs.iter().map(|r| man.full(&dir, r)).collect();
    let sizes: Vec<u64> = recs.iter().map(|r| r.size).collect();
    let bytes_total: u64 = sizes.iter().sum();

    let media = solishadow_core::device::detect(&dir);
    println!(
        "== 介质 {} · 文件 {} · 合计 {} · seed {}",
        media.label(),
        recs.len(),
        human(bytes_total),
        man.seed
    );
    if !label.is_empty() {
        println!("== 标签 {label}");
    }

    // 判别力：一次遍历喂所有窗口。没有 manifest 就跳过。
    let q = if truth.is_some() {
        let q = quality::measure(&dir, &man);
        println!();
        println!("── 判别力（标准答案来自 manifest）──────────────────────────");
        println!(
            "{:<10} {:>10} {:>10} {:>12} {:>9} {:>9}",
            "窗口", "候选文件", "需全量读", "全量读取量", "精确率", "召回"
        );
        for x in &q {
            println!(
                "{:<10} {:>10} {:>10} {:>12} {:>9.3} {:>9.3}",
                format!("{}K", x.window / 1024),
                x.candidate_files,
                x.full_read_files,
                human(x.full_read_bytes),
                x.precision(),
                x.recall()
            );
        }
        q
    } else {
        println!();
        println!("── 判别力：跳过（这个目录没有 manifest，不拿别人的真值凑数）");
        Vec::new()
    };

    // 哈希算法纯 CPU 吞吐：证明"换算法"能不能救 IO
    println!();
    println!("── 哈希 CPU 吞吐（64 KiB × 20000 次）───────────────────────");
    let cpu = hash_cpu(64 * 1024, 20000);
    for (name, gbps) in &cpu {
        println!("{name:<10} {:>8.2} GB/s", gbps);
    }

    // 策略计时
    let strategies = match f.string("strategies") {
        Some(s) => Strategy::parse_set(s),
        None => Strategy::default_set(),
    };
    let algos = pick_algos(f);
    let threads: Vec<usize> = match f.string("threads") {
        Some(s) => s.split(',').filter_map(|x| x.trim().parse().ok()).collect(),
        None => vec![1],
    };
    let mut runs: Vec<Run> = Vec::new();
    println!();
    println!("── 策略实测（每项 {repeat} 遍）────────────────────────────");
    for s in &strategies {
        for a in &algos {
            for th in &threads {
                let mut first: Option<Run> = None;
                let mut walls = Vec::new();
                for _ in 0..repeat {
                    let r = probe::run(*s, *a, &paths, &sizes, *th);
                    walls.push(r.wall_s);
                    // 保留**第一遍**：一遍比一遍热，冷的那次才是真实现场。
                    if first.is_none() {
                        first = Some(r);
                    }
                }
                if let Some(mut r) = first {
                    let med = {
                        let mut v = walls.clone();
                        v.sort_by(f64::total_cmp);
                        v[v.len() / 2]
                    };
                    println!(
                        "{:<18} {:<10} 线程{:<3} 冷{:>6.2}s 中位{:>6.2}s {:>7.0} 文件/s {:>8.1} MB/s  \
                         逻辑{:>8} 设备{:>8} open{:>7} read{:>7} 哈希{:>5.2}s 固定{:>7.1}µs/文件",
                        r.strategy,
                        r.algo,
                        r.threads,
                        r.wall_s,
                        med,
                        r.files_per_s(),
                        r.mb_per_s(),
                        human(r.logical_bytes),
                        human(r.device_bytes),
                        r.opens,
                        r.read_calls,
                        r.hash_s,
                        r.fixed_us_per_file(),
                    );
                    r.per_file_ns.clear();
                    r.wall_median_s = med;
                    runs.push(r);
                }
            }
        }
    }

    let out = serde_json::json!({
        "label": label,
        "media": media.label(),
        "dir": dir.display().to_string(),
        "seed": man.seed,
        "files": recs.len(),
        "bytes": bytes_total,
        "repeat": repeat,
        "truth": truth.is_some(),
        "prefix_len_product": solishadow_core::PREFIX_LEN,
        "concurrency": media.concurrency(),
        "quality": q.iter().map(|x| serde_json::json!({
            "window": x.window,
            "files": x.files,
            "candidate_files": x.candidate_files,
            "full_read_files": x.full_read_files,
            "full_read_bytes": x.full_read_bytes,
            "true_pairs": x.true_pairs,
            "true_pairs_kept": x.true_pairs_kept,
            "candidate_pairs": x.candidate_pairs,
            "false_pairs": x.false_pairs,
            "precision": x.precision(),
            "recall": x.recall(),
        })).collect::<Vec<_>>(),
        "hash_cpu_gbps": cpu.iter().map(|(n, v)| serde_json::json!({"algo": n, "gbps": v}))
            .collect::<Vec<_>>(),
        "runs": runs.iter().map(|r| serde_json::json!({
            "name": r.strategy,
            "algo": r.algo,
            "threads": r.threads,
            "files": r.files,
            "wall_s": r.wall_s,
            "wall_median_s": r.wall_median_s,
            "hash_s": r.hash_s,
            "logical_bytes": r.logical_bytes,
            "device_bytes": r.device_bytes,
            "device_reads": r.device_reads,
            "opens": r.opens,
            "read_calls": r.read_calls,
            "seeks": r.seeks,
            "files_per_s": r.files_per_s(),
            "mb_per_s": r.mb_per_s(),
            "per_file_us_median": r.per_file_us_median(),
            "per_file_us_p95": r.per_file_us_p95(),
            "fixed_us_per_file": r.fixed_us_per_file(),
        })).collect::<Vec<_>>(),
    });
    if let Some(p) = f.string("out") {
        let p = PathBuf::from(p);
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(&p, serde_json::to_vec_pretty(&out).unwrap())
            .map_err(|e| format!("写 {} 失败：{e}", p.display()))?;
        println!();
        println!("== 已写 {}", p.display());
    }
    Ok(())
}

fn pick_algos(f: &Flags) -> Vec<Algo> {
    match f.string("algo") {
        Some(s) => vec![Algo::parse(s).unwrap_or(Algo::Blake3)],
        None => Algo::ALL.to_vec(),
    }
}

// ── probe-media ───────────────────────────────────────────────────────────

fn cmd_probe_media(f: &Flags) -> Result<(), String> {
    let dir = f.dir()?;
    // 目录不存在时向上找一个存在的祖先：介质识别看的是卷，不是这条路径。
    let mut probe = dir.clone();
    while !probe.exists() {
        match probe.parent() {
            Some(p) => probe = p.to_path_buf(),
            None => break,
        }
    }
    let media = solishadow_core::device::detect(&probe);
    println!(
        "{} → {}（并发 {} · 前缀 {} KiB）",
        probe.display(),
        media.label(),
        media.concurrency(),
        media.prefix_len() / 1024
    );
    if f.string("raw").is_some() {
        for (k, v) in winprobe::dump(&probe) {
            println!("  {k:<18} {v}");
        }
    }
    Ok(())
}

// ── 工具 ──────────────────────────────────────────────────────────────────

fn hash_cpu(buf_len: usize, iters: usize) -> Vec<(String, f64)> {
    let buf = vec![0x5Au8; buf_len];
    let mut out = Vec::new();
    for a in Algo::ALL {
        // 预热，避免第一次的指令缓存/分派开销算进去
        let _ = probe::run_hash_only(a, &buf, iters / 10);
        let t = Instant::now();
        let _ = probe::run_hash_only(a, &buf, iters);
        let s = t.elapsed().as_secs_f64();
        let gb = (buf_len * iters) as f64 / 1e9;
        out.push((a.name().to_string(), if s > 0. { gb / s } else { 0. }));
    }
    out
}

fn human(n: u64) -> String {
    const U: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024. && i < U.len() - 1 {
        v /= 1024.;
        i += 1;
    }
    if i == 0 {
        format!("{v:.0} {}", U[i])
    } else {
        format!("{v:.1} {}", U[i])
    }
}
