//! solishadow 的命令行。单文件发行版里它由 `solishadow.exe` 在带参数启动时调用
//! （见 `crates/solishadow-app/src/main.rs` 的分派），也可以单独 `cargo run -p solishadow-cli`。
//!
//! 目标只有一个：让 T1–T4 流水在真实磁盘上端到端跑通，并且能导出结果给任何工具看。

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use solishadow_core::{Confirm, FileKind, ProgressSink, ScanConfig, Stage, scan};

/// CLI 入口：返回进程退出码（0 正常，2 参数/子命令错误）。
///
/// 不接受 `--help` / `--version` —— 无参数时的用法说明由 `solishadow.exe` 自己打印，
/// 这里的 `args` 一定非空。
pub fn main_entry(args: &[String]) -> i32 {
    match run(args) {
        Ok(code) => code,
        Err(msg) => {
            eprintln!("solishadow: {msg}");
            eprintln!();
            usage();
            2
        }
    }
}

fn usage() {
    eprintln!("用法:");
    eprintln!("  solishadow scan <路径>... [选项]");
    eprintln!();
    eprintln!("选项:");
    eprintln!("  --min-size <大小>      最小文件，支持 8k / 64k / 1m / 10m 等（默认 64k，0 = 不过滤）");
    eprintln!("  --confirm <级别>       sample | full | byte（默认 sample，与桌面端一致）");
    eprintln!("  --window <大小>        采样窗口，8k | 16k | 32k | 64k（默认 8k，越小读盘越少、假候选越多）");
    eprintln!("  --follow               跟随符号链接");
    eprintln!("  --images-only          只比对图片（跳过视频、文档与压缩包）");
    eprintln!("  --no-mft               不用 NTFS 直读枚举（强制目录遍历）");
    eprintln!("  --csv <文件>           导出逐文件结果");
    eprintln!("  --top <N>              终端只列前 N 组（默认 20，0 = 全部）");
    eprintln!("  --index <文件>         启用哈希索引缓存（默认关闭）");
    eprintln!("  --verbose              打印文件流水");
}

fn run(args: &[String]) -> Result<i32, String> {
    let mut it = args.iter();
    let cmd = it.next().ok_or("缺少子命令")?;
    if cmd != "scan" {
        return Err(format!("未知子命令 {cmd}"));
    }

    let mut roots: Vec<PathBuf> = Vec::new();
    // CLI 默认采样：与桌面端一致，先把"只读前缀"的结论交出来；
    // 需要逐字节相同时显式传 --confirm full / byte。
    let mut cfg = ScanConfig {
        confirm: Confirm::Sample,
        ..ScanConfig::default()
    };
    let mut csv: Option<PathBuf> = None;
    let mut top: usize = 20;
    let mut verbose = false;

    while let Some(a) = it.next() {
        match a.as_str() {
            "--min-size" => {
                let v = it.next().ok_or("--min-size 缺少值")?;
                cfg.min_size = parse_size(v)?;
            }
            "--confirm" => {
                let v = it.next().ok_or("--confirm 缺少值")?;
                cfg.confirm = match v.as_str() {
                    "sample" => Confirm::Sample,
                    "full" => Confirm::Full,
                    "byte" => Confirm::Byte,
                    other => return Err(format!("未知确认级别 {other}")),
                };
            }
            "--window" => {
                let v = it.next().ok_or("--window 缺少值")?;
                cfg.prefix_len = parse_size(v)? as usize;
                if cfg.prefix_len == 0 {
                    return Err("--window 必须大于 0".into());
                }
            }
            "--follow" => cfg.follow_links = true,
            "--images-only" => cfg.images_only = true,
            "--no-mft" => cfg.use_mft = false,
            "--csv" => csv = Some(PathBuf::from(it.next().ok_or("--csv 缺少值")?)),
            "--top" => {
                top = it
                    .next()
                    .ok_or("--top 缺少值")?
                    .parse()
                    .map_err(|_| "--top 需要数字")?
            }
            "--index" => {
                let v = it.next().ok_or("--index 缺少值")?;
                cfg.cache = Some(solishadow_core::index::shared(PathBuf::from(v)));
            }
            "--verbose" | "-v" => verbose = true,
            other if other.starts_with('-') => return Err(format!("未知选项 {other}")),
            other => roots.push(PathBuf::from(other)),
        }
    }

    if roots.is_empty() {
        return Err("至少要给一个路径".into());
    }
    for r in &roots {
        if !r.exists() {
            return Err(format!("路径不存在：{}", r.display()));
        }
    }

    let sink = ConsoleSink {
        verbose,
        t0: Instant::now(),
        files: AtomicU64::new(0),
    };

    let started = Instant::now();
    let report = scan(&roots, &cfg, &sink);
    let elapsed = started.elapsed();
    let st = &report.stats;

    println!();
    println!("── 结果 ─────────────────────────────────────────────");
    println!("  重复组          {}", st.groups);
    println!("  可释放          {}", human(st.wasted_bytes));
    println!("  扫描文件        {}", st.files_seen);
    println!("  枚举方式        {}", st.enum_method.label());
    println!("  参与比对        {}", st.candidates);
    println!("  同尺寸唯一      {}", st.unique);
    println!("  前缀窗口        {} KB", st.prefix_len / 1024);
    println!("  跳过（小于阈值）{}", st.skipped_small);
    println!("  跳过（非图片）  {}", st.skipped_nonimage);
    println!("  读取失败        {}", st.read_errors);
    println!(
        "  读取量          前缀 {} / 全量 {}（合计 {}）",
        human(st.prefix_bytes),
        human(st.full_bytes),
        human(st.prefix_bytes + st.full_bytes)
    );
    if st.cache_hits > 0 {
        // 命中发生在**前缀阶段**：窗口哈希直接来自索引，内容一个字节都没读。
        println!(
            "  索引命中        {} 个文件（省下 {} 内容读取）",
            st.cache_hits,
            human(st.cache_bytes)
        );
    }
    if let Some(cache) = cfg.cache.clone() {
        if let Ok(mut g) = cache.lock() {
            match g.save() {
                Ok(saved) if saved.rows > 0 => println!(
                    "  索引            已写入 {}（{} 条，本次 {} 行）",
                    human(saved.bytes),
                    saved.entries,
                    saved.rows
                ),
                Ok(saved) => println!(
                    "  索引            无变化（{} 条，{}）",
                    saved.entries,
                    human(saved.bytes)
                ),
                Err(e) => eprintln!("  索引写入失败：{e}"),
            }
        }
    }
    println!(
        "  耗时            {:.2}s（{}/s 文件，{}/s 读取）",
        elapsed.as_secs_f64(),
        rate(st.files_seen, elapsed.as_secs_f64()),
        human_f((st.prefix_bytes + st.full_bytes) as f64 / elapsed.as_secs_f64().max(1e-9))
    );

    if report.groups.is_empty() {
        println!();
        println!("  没有找到重复文件。");
        println!("  提示：用 -v 看每个文件被淘汰的原因（同尺寸无对手 / 小于阈值 / 读取失败）。");
    } else {
        let show = if top == 0 {
            report.groups.len()
        } else {
            top.min(report.groups.len())
        };
        println!();
        println!("── 前 {show} 组（每组第一项为建议保留）──────────────");
        for (i, g) in report.groups.iter().take(show).enumerate() {
            println!(
                "  #{:<3} {:<10} ×{:<3} 省 {:<9} {}{}",
                i + 1,
                human(g.size),
                g.files.len(),
                human(g.wasted()),
                short_hash(&g.hash),
                if g.confidence == Confirm::Sample {
                    "（仅前缀确认）"
                } else {
                    ""
                },
            );
            for (j, f) in g.files.iter().enumerate() {
                println!(
                    "        {} {}",
                    if j == 0 { "保留" } else { "     " },
                    f.path.display()
                );
            }
        }
        if show < report.groups.len() {
            println!(
                "  … 还有 {} 组，用 --top 0 全部列出",
                report.groups.len() - show
            );
        }
    }

    if let Some(path) = csv {
        write_csv(&path, &report).map_err(|e| format!("写 CSV 失败：{e}"))?;
        println!();
        println!("  已导出 {}", path.display());
    }

    Ok(0)
}

fn write_csv(path: &PathBuf, report: &solishadow_core::ScanReport) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    writeln!(f, "group,role,size,hash,path")?;
    for (gi, g) in report.groups.iter().enumerate() {
        for (fi, file) in g.files.iter().enumerate() {
            writeln!(
                f,
                "{},{},{},{},{}",
                gi + 1,
                if fi == 0 { "keep" } else { "dup" },
                g.size,
                short_hash(&g.hash),
                csv_escape(&file.path.to_string_lossy())
            )?;
        }
    }
    Ok(())
}

fn csv_escape(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn short_hash(h: &[u8; 32]) -> String {
    blake3_hex(h)[..16].to_string()
}

/// 不引入 hex crate：自己拼 16 进制。
fn blake3_hex(h: &[u8; 32]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(64);
    for b in h {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0xf) as usize] as char);
    }
    s
}

fn parse_size(s: &str) -> Result<u64, String> {
    let t = s.trim().to_ascii_lowercase();
    let (num, mult) = if let Some(v) = t.strip_suffix("kb").or_else(|| t.strip_suffix("k")) {
        (v, 1024u64)
    } else if let Some(v) = t.strip_suffix("mb").or_else(|| t.strip_suffix("m")) {
        (v, 1024 * 1024)
    } else if let Some(v) = t.strip_suffix("gb").or_else(|| t.strip_suffix("g")) {
        (v, 1024 * 1024 * 1024)
    } else {
        (t.as_str(), 1)
    };
    num.trim()
        .parse::<u64>()
        .map(|n| n * mult)
        .map_err(|_| format!("无法解析大小 {s}"))
}

fn human(n: u64) -> String {
    human_f(n as f64)
}

fn human_f(n: f64) -> String {
    const U: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = n;
    let mut i = 0;
    while v >= 1024.0 && i < U.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{v:.0} {}", U[i])
    } else {
        format!("{v:.1} {}", U[i])
    }
}

fn rate(n: u64, secs: f64) -> String {
    if secs <= 0.0 {
        return n.to_string();
    }
    let r = n as f64 / secs;
    if r >= 1000.0 {
        format!("{:.1}k", r / 1000.0)
    } else {
        format!("{r:.0}")
    }
}

/// 只往 stderr 打，保证 stdout 里的结果是干净的（方便管道）。
struct ConsoleSink {
    verbose: bool,
    t0: Instant,
    files: AtomicU64,
}

impl ProgressSink for ConsoleSink {
    fn stage(&self, stage: Stage, detail: &str) {
        eprintln!(
            "[{:>6.2}s] {} {}",
            self.t0.elapsed().as_secs_f64(),
            stage.label(),
            detail
        );
    }

    fn file(&self, kind: FileKind, path: &std::path::Path, size: u64) {
        let n = self.files.fetch_add(1, Ordering::Relaxed) + 1;
        if self.verbose {
            let tag = match kind {
                FileKind::Candidate => "候选",
                FileKind::Unique => "唯一",
                FileKind::SkippedSmall => "跳过",
                FileKind::Error => "失败",
            };
            eprintln!("   {:>7} {} {} {}", n, tag, human(size), path.display());
        }
    }

    /// 流式出口：候选组一出现就报（前缀阶段），定案时再报一次。
    fn candidate_group(&self, size: u64, prefix: &[u8; 32], files: &[solishadow_core::FileEntry]) {
        if self.verbose {
            eprintln!(
                "   ~ 候选组 {} ×{} 前缀 {}",
                human(size),
                files.len(),
                short_hash(prefix)
            );
        }
    }

    fn resolve_group(&self, _size: u64, _prefix: &[u8; 32], groups: &[solishadow_core::DupGroup]) {
        if self.verbose {
            for g in groups {
                eprintln!(
                    "   + 组 {} ×{} {}",
                    human(g.size),
                    g.files.len(),
                    short_hash(&g.hash)
                );
            }
        }
    }
}
