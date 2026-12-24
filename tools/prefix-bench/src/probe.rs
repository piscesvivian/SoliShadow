//! 逐个策略在真实磁盘上跑一遍，量三件事：**每文件几次 I/O、从设备拉了多少字节、多久**。
//!
//! 三个反直觉的点决定了这套测量的形状：
//!
//! 1. **逻辑字节 ≠ 设备字节**。`read()` 返回的字节数只说明代码"要"了多少；
//!    想吃掉 256 KiB 却只用了 64 KiB，光看返回值是看不出来的。所以另读一份
//!    `GetProcessIoCounters().ReadTransferCount`（进程真正从设备拿到的字节）来对齐。
//! 2. **open 与 seek 是要单独数的**。慢盘上"每文件固定成本"主要来自 open，
//!    64 KiB vs 8 KiB 的差别在 USB 上常常小于一次 open 的抖动。
//! 3. **哈希 CPU 时间要单独记**。只有当它就快追上 IO 时间时，换哈希算法才有意义；
//!    否则那只是把一个不占时间的环节换个实现。
//!
//! 同一份工作既跑单线程也跑多线程（`threads`），因为"每个文件读多少"和
//! "同时读几个文件"是同一个问题的两半 —— 介质不知道窗口多大，但一定知道
//! 队列深到几会开始互相踩。

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

/// 旧实现（改造前 `solishadow-core/hash.rs` 的 `prefix_hash_len`）：
/// `BufReader::with_capacity(256 KiB)` + 只取 64 KiB。
///
/// 留在这里是为了让"改造前"这条曲线**永远可复现** —— 产品代码修好之后，
/// 基准仍然能量出旧的读放大量。
pub const LEGACY_BUF: usize = 256 * 1024;

/// 一次策略跑完的观测值。
#[derive(Clone, Debug, Default)]
pub struct Run {
    pub strategy: String,
    pub algo: String,
    pub threads: usize,
    pub files: u64,
    /// 墙钟时间
    pub wall_s: f64,
    /// 多遍里的中位数（`wall_s` 保留第一遍 = 最冷的那次）
    pub wall_median_s: f64,
    /// 其中算哈希花了多少（各线程累加，是 wall_s 的子集）
    pub hash_s: f64,
    /// 代码通过 read() 拿到的字节（= 逻辑读取量）
    pub logical_bytes: u64,
    /// 进程从设备实际拉到的字节（GetProcessIoCounters 差值）
    pub device_bytes: u64,
    /// 进程读操作的次数（设备层）
    pub device_reads: u64,
    pub opens: u64,
    pub read_calls: u64,
    pub seeks: u64,
    pub per_file_ns: Vec<u64>,
}

impl Run {
    pub fn per_file_us_median(&self) -> f64 {
        percentile_us(&self.per_file_ns, 0.5)
    }
    pub fn per_file_us_p95(&self) -> f64 {
        percentile_us(&self.per_file_ns, 0.95)
    }
    pub fn files_per_s(&self) -> f64 {
        if self.wall_s > 0. {
            self.files as f64 / self.wall_s
        } else {
            0.
        }
    }
    pub fn mb_per_s(&self) -> f64 {
        if self.wall_s > 0. {
            self.logical_bytes as f64 / 1e6 / self.wall_s
        } else {
            0.
        }
    }
    /// 固定成本：把哈希时间从单文件耗时里扣掉，剩下的就是打开 / 读取 / 系统调用。
    pub fn fixed_us_per_file(&self) -> f64 {
        if self.files == 0 {
            return 0.;
        }
        ((self.wall_s - self.hash_s).max(0.) * 1e6) / self.files as f64
    }
}

fn percentile_us(v: &[u64], q: f64) -> f64 {
    if v.is_empty() {
        return 0.;
    }
    let mut s = v.to_vec();
    s.sort_unstable();
    let ix = ((s.len() as f64 - 1.) * q).round() as usize;
    s[ix] as f64 / 1000.
}

// ── 进程级设备计数 ────────────────────────────────────────────────────────

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct IoCounters {
    read_ops: u64,
    write_ops: u64,
    other_ops: u64,
    read_bytes: u64,
    write_bytes: u64,
    other_bytes: u64,
}

#[cfg(windows)]
fn io_counters() -> Option<IoCounters> {
    unsafe extern "system" {
        fn GetProcessIoCounters(handle: isize, counters: *mut IoCounters) -> i32;
    }
    const CURRENT_PROCESS: isize = -1;
    let mut c = IoCounters::default();
    let ok = unsafe { GetProcessIoCounters(CURRENT_PROCESS, &mut c) };
    (ok != 0).then_some(c)
}

#[cfg(not(windows))]
fn io_counters() -> Option<IoCounters> {
    None
}

// ── 计数读取器 ────────────────────────────────────────────────────────────

struct Counting {
    file: File,
    read_calls: u64,
    seeks: u64,
}

impl Counting {
    fn open(path: &Path) -> io::Result<Self> {
        Ok(Self {
            file: File::open(path)?,
            read_calls: 0,
            seeks: 0,
        })
    }
}

impl Read for Counting {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.file.read(buf)?;
        self.read_calls += 1;
        Ok(n)
    }
}

impl Seek for Counting {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.seeks += 1;
        self.file.seek(pos)
    }
}

/// 尽量填满缓冲：一次 `read` 可能只给一部分，窗口必须是确定的长度。
fn read_full<R: Read>(r: &mut R, buf: &mut [u8]) -> io::Result<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        match r.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(filled)
}

// ── 哈希算法 ──────────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Algo {
    Blake3,
    Xxh3_64,
    Xxh3_128,
}

impl Algo {
    pub const ALL: [Algo; 3] = [Algo::Blake3, Algo::Xxh3_64, Algo::Xxh3_128];

    pub fn name(self) -> &'static str {
        match self {
            Algo::Blake3 => "blake3",
            Algo::Xxh3_64 => "xxh3-64",
            Algo::Xxh3_128 => "xxh3-128",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "blake3" => Some(Algo::Blake3),
            "xxh3-64" => Some(Algo::Xxh3_64),
            "xxh3-128" => Some(Algo::Xxh3_128),
            _ => None,
        }
    }
}

enum H {
    B(blake3::Hasher),
    X64(u64),
    X128(u128),
}

impl H {
    fn new(a: Algo) -> Self {
        match a {
            Algo::Blake3 => H::B(blake3::Hasher::new()),
            Algo::Xxh3_64 => H::X64(0),
            Algo::Xxh3_128 => H::X128(0),
        }
    }

    fn update(&mut self, buf: &[u8]) {
        match self {
            H::B(h) => {
                h.update(buf);
            }
            H::X64(s) => {
                *s = s.wrapping_add(xxhash_rust::xxh3::xxh3_64(buf));
            }
            H::X128(s) => {
                *s ^= xxhash_rust::xxh3::xxh3_128(buf);
            }
        }
    }

    fn finish(self) -> u128 {
        match self {
            H::B(h) => u128::from_le_bytes(h.finalize().as_bytes()[..16].try_into().unwrap()),
            H::X64(s) => s as u128,
            H::X128(s) => s,
        }
    }
}

/// 纯 CPU 哈希：同一块内存反复算，用来判断"换算法"值不值得。
pub fn run_hash_only(algo: Algo, buf: &[u8], iters: usize) -> u128 {
    let mut h = H::new(algo);
    for _ in 0..iters {
        h.update(buf);
    }
    std::hint::black_box(h.finish())
}

// ── 策略 ──────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug)]
pub enum Strategy {
    /// 只取元数据：等价于"索引命中，只做 stat"
    Stat,
    /// 整份读完再哈希（全量确认档）
    Full,
    /// 只读头 W 字节（采样确认档）
    Prefix(usize),
    /// 头 W 字节，但**绕过系统缓存**（`FILE_FLAG_NO_BUFFERING`）：
    /// 只有这样才能量到"这块盘真实读一个文件要多久"，而不是内存带宽。
    Direct(usize),
    /// 头 + 尾两段
    PrefixTail { head: usize, tail: usize },
    /// 改造前的实现：BufReader(256 KiB) + 只取 W 字节
    Legacy(usize),
}

impl Strategy {
    pub fn name(self) -> String {
        match self {
            Strategy::Stat => "stat".into(),
            Strategy::Full => "full".into(),
            Strategy::Prefix(w) => format!("prefix@{}k", w / 1024),
            Strategy::Direct(w) => format!("direct@{}k", w / 1024),
            Strategy::PrefixTail { head, tail } => {
                format!("prefix+tail@{}k+{}k", head / 1024, tail / 1024)
            }
            Strategy::Legacy(w) => format!("legacy@{}k", w / 1024),
        }
    }

    /// 环境变量 `PB_STRATEGIES` 可覆盖（逗号分隔，如 `prefix@16k,full`）。
    pub fn parse_set(spec: &str) -> Vec<Strategy> {
        spec.split(',')
            .filter_map(|s| match s.trim() {
                "stat" => Some(Strategy::Stat),
                "full" => Some(Strategy::Full),
                other => {
                    if let Some(rest) = other.strip_prefix("legacy@") {
                        parse_k(rest).map(Strategy::Legacy)
                    } else if let Some(rest) = other.strip_prefix("direct@") {
                        parse_k(rest).map(Strategy::Direct)
                    } else if let Some(rest) = other.strip_prefix("prefix@") {
                        parse_k(rest).map(Strategy::Prefix)
                    } else if let Some(rest) = other.strip_prefix("tail@") {
                        let (a, b) = rest.split_once('+')?;
                        Some(Strategy::PrefixTail {
                            head: parse_k(a)?,
                            tail: parse_k(b)?,
                        })
                    } else {
                        None
                    }
                }
            })
            .collect()
    }

    pub fn default_set() -> Vec<Strategy> {
        vec![
            Strategy::Stat,
            Strategy::Legacy(64 * 1024),
            Strategy::Prefix(64 * 1024),
            Strategy::Prefix(32 * 1024),
            Strategy::Prefix(16 * 1024),
            Strategy::Prefix(8 * 1024),
            Strategy::Prefix(4 * 1024),
            Strategy::PrefixTail {
                head: 16 * 1024,
                tail: 8 * 1024,
            },
            Strategy::Full,
        ]
    }
}

fn parse_k(s: &str) -> Option<usize> {
    let t = s.trim().trim_end_matches(['b', 'B']);
    let (num, mult) = if let Some(v) = t.strip_suffix(['k', 'K']) {
        (v, 1024usize)
    } else if let Some(v) = t.strip_suffix(['m', 'M']) {
        (v, 1024 * 1024)
    } else {
        (t, 1)
    };
    num.parse::<usize>().ok().map(|n| n * mult)
}

// ── 执行 ──────────────────────────────────────────────────────────────────

/// 4 KiB 对齐的缓冲：`FILE_FLAG_NO_BUFFERING` 要求缓冲地址、长度、偏移三者
/// 都是扇区大小的整数倍，否则 `ReadFile` 直接 `ERROR_INVALID_PARAMETER`。
struct Aligned {
    raw: Vec<u8>,
    off: usize,
}

impl Aligned {
    fn new(len: usize) -> Self {
        let raw = vec![0u8; len + 4096];
        let addr = raw.as_ptr() as usize;
        let off = (4096 - addr % 4096) % 4096;
        Self { raw, off }
    }

    fn slice(&mut self, len: usize) -> &mut [u8] {
        &mut self.raw[self.off..self.off + len]
    }

    fn bytes(&self, len: usize) -> &[u8] {
        &self.raw[self.off..self.off + len]
    }
}

/// 绕过系统缓存打开：读的字节必须真的来自设备。
#[cfg(windows)]
fn open_direct(path: &Path) -> Option<File> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_FLAG_NO_BUFFERING: u32 = 0x2000_0000;
    std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_NO_BUFFERING)
        .open(path)
        .ok()
}

#[cfg(not(windows))]
fn open_direct(path: &Path) -> Option<File> {
    File::open(path).ok()
}

/// 一个线程的局部累计。线程之间不共享任何可变状态，最后相加。
#[derive(Default)]
struct Tally {
    logical_bytes: u64,
    opens: u64,
    read_calls: u64,
    seeks: u64,
    hash_ns: u64,
    per_file_ns: Vec<u64>,
}

impl Tally {
    fn merge(&mut self, o: Tally) {
        self.logical_bytes += o.logical_bytes;
        self.opens += o.opens;
        self.read_calls += o.read_calls;
        self.seeks += o.seeks;
        self.hash_ns += o.hash_ns;
        self.per_file_ns.extend(o.per_file_ns);
    }
}

fn one_file(
    strategy: Strategy,
    algo: Algo,
    path: &Path,
    size: u64,
    buf: &mut Vec<u8>,
    t: &mut Tally,
) {
    let started = Instant::now();
    match strategy {
        Strategy::Stat => {
            let _ = std::fs::metadata(path);
            t.opens += 1;
        }
        Strategy::Full => {
            let Ok(mut f) = File::open(path) else { return };
            t.opens += 1;
            if buf.len() < LEGACY_BUF {
                buf.resize(LEGACY_BUF, 0);
            }
            let mut h = H::new(algo);
            loop {
                let n = match f.read(buf) {
                    Ok(0) => break,
                    Ok(n) => n,
                    Err(_) => break,
                };
                t.read_calls += 1;
                t.logical_bytes += n as u64;
                let s = Instant::now();
                h.update(&buf[..n]);
                t.hash_ns += s.elapsed().as_nanos() as u64;
            }
            std::hint::black_box(h.finish());
        }
        Strategy::Prefix(w) => {
            let Ok(mut f) = Counting::open(path) else {
                return;
            };
            t.opens += 1;
            if buf.len() < w {
                buf.resize(w, 0);
            }
            let n = read_full(&mut f, &mut buf[..w]).unwrap_or(0);
            t.read_calls += f.read_calls;
            t.logical_bytes += n as u64;
            let s = Instant::now();
            let mut h = H::new(algo);
            h.update(&buf[..n]);
            t.hash_ns += s.elapsed().as_nanos() as u64;
            std::hint::black_box(h.finish());
        }
        Strategy::Direct(w) => {
            // 绕过缓存：读的是设备，不是内存。缓冲区与长度都要 4 KiB 对齐。
            let Some(mut f) = open_direct(path) else { return };
            t.opens += 1;
            let mut ab = Aligned::new(w);
            let n = read_full(&mut f, ab.slice(w)).unwrap_or(0);
            t.read_calls += 1;
            t.logical_bytes += n as u64;
            let s = Instant::now();
            let mut h = H::new(algo);
            h.update(ab.bytes(n));
            t.hash_ns += s.elapsed().as_nanos() as u64;
            std::hint::black_box(h.finish());
        }
        Strategy::PrefixTail { head, tail } => {
            let Ok(mut f) = Counting::open(path) else {
                return;
            };
            t.opens += 1;
            if buf.len() < head.max(tail) {
                buf.resize(head.max(tail), 0);
            }
            let s = Instant::now();
            let mut h = H::new(algo);
            let n = read_full(&mut f, &mut buf[..head]).unwrap_or(0);
            t.logical_bytes += n as u64;
            h.update(&buf[..n]);
            // 只有"头 + 尾"没覆盖整份文件时才需要第二段
            if size > (head + tail) as u64 && f.seek(SeekFrom::Start(size - tail as u64)).is_ok() {
                let m = read_full(&mut f, &mut buf[..tail]).unwrap_or(0);
                t.logical_bytes += m as u64;
                h.update(&buf[..m]);
            }
            t.read_calls += f.read_calls;
            t.seeks += f.seeks;
            t.hash_ns += s.elapsed().as_nanos() as u64;
            std::hint::black_box(h.finish());
        }
        Strategy::Legacy(w) => {
            // 逐字复刻改造前的实现
            let Ok(f) = File::open(path) else { return };
            t.opens += 1;
            let mut reader = io::BufReader::with_capacity(LEGACY_BUF, f);
            if buf.len() < w {
                buf.resize(w, 0);
            }
            let n = read_full(&mut reader, &mut buf[..w]).unwrap_or(0);
            t.read_calls += 1;
            t.logical_bytes += n as u64;
            let s = Instant::now();
            let mut h = H::new(algo);
            h.update(&buf[..n]);
            t.hash_ns += s.elapsed().as_nanos() as u64;
            std::hint::black_box(h.finish());
        }
    }
    t.per_file_ns.push(started.elapsed().as_nanos() as u64);
}

/// 跑一个策略。`threads = 1` 时就是单线程；>1 时按连续片段切分（路径已排序，
/// 连续片段 ≈ 连续的目录，读起来接近顺序）。
pub fn run(strategy: Strategy, algo: Algo, paths: &[PathBuf], sizes: &[u64], threads: usize) -> Run {
    let threads = threads.max(1).min(paths.len().max(1));
    let mut run = Run {
        strategy: strategy.name(),
        algo: algo.name().into(),
        threads,
        files: paths.len() as u64,
        ..Default::default()
    };

    let before = io_counters();
    let t_all = Instant::now();
    let total = Tally::default();
    let total = if threads == 1 {
        let mut t = total;
        let mut buf = Vec::new();
        for (p, s) in paths.iter().zip(sizes) {
            one_file(strategy, algo, p, *s, &mut buf, &mut t);
        }
        t
    } else {
        let chunk = paths.len().div_ceil(threads);
        let boxed = Mutex::new(total);
        std::thread::scope(|scope| {
            let mut handles = Vec::new();
            for (ix, path_slice) in paths.chunks(chunk).enumerate() {
                // 与切片对应的 sizes 也要切出来
                let base = ix * chunk;
                let n = path_slice.len();
                let size_slice = &sizes[base..base + n];
                let boxed = &boxed;
                handles.push(scope.spawn(move || {
                    let mut t = Tally::default();
                    let mut buf = Vec::new();
                    for (p, s) in path_slice.iter().zip(size_slice) {
                        one_file(strategy, algo, p, *s, &mut buf, &mut t);
                    }
                    boxed.lock().unwrap().merge(t);
                }));
            }
            for h in handles {
                let _ = h.join();
            }
        });
        boxed.into_inner().unwrap()
    };

    run.wall_s = t_all.elapsed().as_secs_f64();
    run.hash_s = total.hash_ns as f64 / 1e9;
    run.logical_bytes = total.logical_bytes;
    run.opens = total.opens;
    run.read_calls = total.read_calls;
    run.seeks = total.seeks;
    run.per_file_ns = total.per_file_ns;
    if let (Some(a), Some(b)) = (before, io_counters()) {
        run.device_bytes = b.read_bytes.saturating_sub(a.read_bytes);
        run.device_reads = b.read_ops.saturating_sub(a.read_ops);
    }
    run
}
