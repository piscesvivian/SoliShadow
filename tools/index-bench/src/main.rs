//! 独立基准：postcard 单文件索引 vs rusqlite(bundled) 单表索引。
//!
//! 用法（在仓库根目录）：
//! ```text
//! cargo run --release --manifest-path tools/index-bench/Cargo.toml -- run-all
//! cargo run --release --manifest-path tools/index-bench/Cargo.toml -- run-all --sizes 20000,1000000 --runs 3
//! ```
//!
//! 子命令：
//!   build  --impl postcard|sqlite --rows N --out PATH
//!   bench  --impl postcard|sqlite --store PATH --reps 5
//!   run-all [--sizes 20000,1000000] [--runs 3]
//!
//! 每个 build / bench 都跑在独立子进程里，内存峰值互不污染；
//! 冷启动时间 = 进程打开已有索引 → 数据/语句可执行之间的耗时。

mod data;
mod mem;
mod postcard_store;
mod sqlite_store;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

pub type AnyResult<T> = Result<T, Box<dyn std::error::Error>>;

/// 一次 bench 子进程的全部观测值。
pub struct Numbers {
    pub rows: u64,
    pub cold_ms: f64,
    pub load_peak: usize,
    pub query_peak: usize,
    pub dup_first_ms: f64,
    pub dup_ms: f64,
    pub dup_count: u64,
    pub prefix_first_ms: f64,
    pub prefix_ms: f64,
    pub prefix_count: u64,
    pub ext_first_ms: f64,
    pub ext_ms: f64,
    pub ext_count: u64,
}

pub fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

pub fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

/// 第一次执行的耗时单独记（冷页/冷计划），随后重复 reps 次取中位数。
pub fn measure(reps: usize, mut f: impl FnMut() -> u64) -> (f64, f64, u64) {
    let t = Instant::now();
    let count = f();
    let first = ms(t);

    let mut times = Vec::with_capacity(reps);
    for _ in 0..reps {
        let t = Instant::now();
        let c = f();
        debug_assert_eq!(c, count, "重复执行的结果应稳定");
        times.push(ms(t));
    }
    (first, median(times), count)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("build") => cmd_build(&args[1..]),
        Some("bench") => cmd_bench(&args[1..]),
        Some("run-all") | None => cmd_run_all(&args[1..]),
        Some(other) => {
            eprintln!("未知子命令: {other}（可用: build / bench / run-all）");
            std::process::exit(2);
        }
    };
    if let Err(e) = result {
        eprintln!("失败: {e}");
        std::process::exit(1);
    }
}

fn get_arg<'a>(args: &'a [String], key: &str) -> Option<&'a str> {
    let prefix = format!("{key}=");
    let mut i = 0;
    while i < args.len() {
        if args[i] == key {
            return args.get(i + 1).map(String::as_str);
        }
        if let Some(v) = args[i].strip_prefix(&prefix) {
            return Some(v);
        }
        i += 1;
    }
    None
}

fn cmd_build(args: &[String]) -> AnyResult<()> {
    let impl_name = get_arg(args, "--impl").unwrap_or("postcard");
    let n: usize = get_arg(args, "--rows")
        .unwrap_or("20000")
        .parse()
        .map_err(|_| "无效的 --rows")?;
    let out = PathBuf::from(get_arg(args, "--out").ok_or("缺少 --out")?);

    let t = Instant::now();
    let rows = data::rows(n, 0xBEEF);
    let gen_ms = ms(t);

    let t = Instant::now();
    let bytes = match impl_name {
        "postcard" => postcard_store::build(&rows, &out)?,
        "sqlite" => sqlite_store::build(&rows, &out)?,
        other => return Err(format!("未知 --impl: {other}").into()),
    };
    let build_ms = ms(t);

    println!(
        "build rows={} gen_ms={gen_ms:.2} build_ms={build_ms:.2} store_bytes={bytes}",
        rows.len()
    );
    Ok(())
}

fn cmd_bench(args: &[String]) -> AnyResult<()> {
    let impl_name = get_arg(args, "--impl").unwrap_or("postcard");
    let reps: usize = get_arg(args, "--reps")
        .and_then(|v| v.parse().ok())
        .unwrap_or(5);
    let store = PathBuf::from(get_arg(args, "--store").ok_or("缺少 --store")?);

    let sampler = mem::Sampler::start();
    let base = mem::working_set();

    let nums = match impl_name {
        "postcard" => postcard_store::bench(&store, reps, &sampler)?,
        "sqlite" => sqlite_store::bench(&store, reps, &sampler)?,
        other => return Err(format!("未知 --impl: {other}").into()),
    };

    // 整进程峰值由 OS 记录，采样线程漏掉的短尖峰也能覆盖。
    let os_peak = mem::os_peak_working_set();

    println!(
        "bench rows={} cold_ms={:.3} base_mb={:.1} load_peak_mb={:.1} query_peak_mb={:.1} os_peak_mb={:.1} \
         dup_first_ms={:.3} dup_ms={:.3} dup_count={} \
         prefix_first_ms={:.3} prefix_ms={:.3} prefix_count={} \
         ext_first_ms={:.3} ext_ms={:.3} ext_count={}",
        nums.rows,
        nums.cold_ms,
        base as f64 / 1048576.0,
        nums.load_peak as f64 / 1048576.0,
        nums.query_peak as f64 / 1048576.0,
        os_peak as f64 / 1048576.0,
        nums.dup_first_ms,
        nums.dup_ms,
        nums.dup_count,
        nums.prefix_first_ms,
        nums.prefix_ms,
        nums.prefix_count,
        nums.ext_first_ms,
        nums.ext_ms,
        nums.ext_count,
    );
    Ok(())
}

struct RunAgg {
    rows: usize,
    impl_name: &'static str,
    store_mb: f64,
    build_ms: f64,
    cold_ms: f64,
    mem_peak_mb: f64,
    dup_first_ms: f64,
    dup_ms: f64,
    dup_count: u64,
    prefix_first_ms: f64,
    prefix_ms: f64,
    prefix_count: u64,
    ext_first_ms: f64,
    ext_ms: f64,
    ext_count: u64,
}

fn cmd_run_all(args: &[String]) -> AnyResult<()> {
    let sizes: Vec<usize> = get_arg(args, "--sizes")
        .unwrap_or("20000,1000000")
        .split(',')
        .map(|s| s.trim().parse().expect("无效的 --sizes"))
        .collect();
    let runs: usize = get_arg(args, "--runs")
        .and_then(|v| v.parse().ok())
        .unwrap_or(3);

    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("target")
        .join("index-bench");
    std::fs::create_dir_all(&dir)?;

    let exe = std::env::current_exe()?;
    let mut aggs: Vec<RunAgg> = Vec::new();

    for &n in &sizes {
        for impl_name in ["postcard", "sqlite"] {
            let ext = if impl_name == "postcard" { "bin" } else { "db" };
            let store = dir.join(format!("{impl_name}-{n}.{ext}"));

            let build_out = run_child(
                &exe,
                &[
                    "build",
                    "--impl",
                    impl_name,
                    "--rows",
                    &n.to_string(),
                    "--out",
                    &store.to_string_lossy(),
                ],
            )?;
            for line in build_out.lines() {
                if line.starts_with("plan ") {
                    println!("  [{impl_name} {n}] {line}");
                }
            }
            let build = parse_kv(
                build_out
                    .lines()
                    .find(|l| l.starts_with("build "))
                    .ok_or("build 输出缺失")?
                    .trim_start_matches("build "),
            )?;
            let store_mb = build["store_bytes"] / 1048576.0;
            let build_ms = build["gen_ms"] + build["build_ms"];

            let mut metrics: Vec<HashMap<String, f64>> = Vec::new();
            for _ in 0..runs {
                let out = run_child(
                    &exe,
                    &[
                        "bench",
                        "--impl",
                        impl_name,
                        "--store",
                        &store.to_string_lossy(),
                        "--reps",
                        "5",
                    ],
                )?;
                let line = out
                    .lines()
                    .find(|l| l.starts_with("bench "))
                    .ok_or("bench 输出缺失")?;
                metrics.push(parse_kv(line.trim_start_matches("bench "))?);
            }

            let pick = |k: &str| -> Vec<f64> { metrics.iter().map(|m| m[k]).collect() };
            let counts = |k: &str| -> u64 {
                let vals: Vec<u64> = metrics.iter().map(|m| m[k] as u64).collect();
                for w in vals.windows(2) {
                    debug_assert_eq!(w[0], w[1], "同一方案重复运行结果应一致");
                }
                vals[0]
            };

            aggs.push(RunAgg {
                rows: n,
                impl_name,
                store_mb,
                build_ms,
                cold_ms: median(pick("cold_ms")),
                mem_peak_mb: median(pick("os_peak_mb")),
                dup_first_ms: median(pick("dup_first_ms")),
                dup_ms: median(pick("dup_ms")),
                dup_count: counts("dup_count"),
                prefix_first_ms: median(pick("prefix_first_ms")),
                prefix_ms: median(pick("prefix_ms")),
                prefix_count: counts("prefix_count"),
                ext_first_ms: median(pick("ext_first_ms")),
                ext_ms: median(pick("ext_ms")),
                ext_count: counts("ext_count"),
            });
        }
    }

    print_tables(&aggs, runs);
    verify_counts(&aggs, &sizes);
    Ok(())
}

fn run_child(exe: &Path, args: &[&str]) -> AnyResult<String> {
    let out = Command::new(exe).args(args).output()?;
    if !out.status.success() {
        return Err(format!(
            "子进程 {:?} 失败:\n{}",
            args,
            String::from_utf8_lossy(&out.stderr)
        )
        .into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn parse_kv(s: &str) -> AnyResult<HashMap<String, f64>> {
    let mut map = HashMap::new();
    for token in s.split_whitespace() {
        if let Some((k, v)) = token.split_once('=') {
            map.insert(k.to_string(), v.parse::<f64>()?);
        }
    }
    Ok(map)
}

fn fmt_size(n: usize) -> String {
    format!("{} 万", n.div_ceil(10_000))
}

fn print_tables(aggs: &[RunAgg], runs: usize) {
    println!();
    println!("=== 启动与内存（{runs} 次运行的中位数）===");
    println!("| 规模 | 方案 | 索引文件 | 构建耗时 | 冷启动到可查询 | 进程内存峰值 |");
    println!("|---|---|---|---|---|---|");
    for a in aggs {
        println!(
            "| {} 条 | {} | {:.1} MB | {:.2} s | {:.1} ms | {:.1} MB |",
            fmt_size(a.rows),
            a.impl_name,
            a.store_mb,
            a.build_ms / 1000.0,
            a.cold_ms,
            a.mem_peak_mb
        );
    }

    println!();
    println!("=== 三类查询（首次 / 热查询中位数，4 个目录前缀、10 个扩展名合计）===");
    println!(
        "| 规模 | 方案 | 重复大小分组 | 目录前缀过滤 | 扩展名过滤 | 命中（组 / 行 / 行） |"
    );
    println!("|---|---|---|---|---|---|");
    for a in aggs {
        println!(
            "| {} 条 | {} | {:.2} / {:.2} ms | {:.2} / {:.2} ms | {:.2} / {:.2} ms | {} / {} / {} |",
            fmt_size(a.rows),
            a.impl_name,
            a.dup_first_ms,
            a.dup_ms,
            a.prefix_first_ms,
            a.prefix_ms,
            a.ext_first_ms,
            a.ext_ms,
            a.dup_count,
            a.prefix_count,
            a.ext_count
        );
    }
}

fn verify_counts(aggs: &[RunAgg], sizes: &[usize]) {
    println!();
    for &n in sizes {
        let pair: Vec<&RunAgg> = aggs.iter().filter(|a| a.rows == n).collect();
        if pair.len() != 2 {
            continue;
        }
        let ok = pair[0].dup_count == pair[1].dup_count
            && pair[0].prefix_count == pair[1].prefix_count
            && pair[0].ext_count == pair[1].ext_count;
        println!(
            "计数校验 {} 条: {}（重复组 {}、前缀 {}、扩展名 {}）",
            n,
            if ok { "一致 OK" } else { "不一致 !!" },
            pair[0].dup_count,
            pair[0].prefix_count,
            pair[0].ext_count
        );
    }
}
