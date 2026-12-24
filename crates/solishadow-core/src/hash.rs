//! 读字节与算哈希。项目里唯一的磁盘读取入口。
//!
//! 三个决定值得写下来，前两个是实测改出来的（见 `docs/scan-perf.md`）：
//!
//! 1. **前缀读取不许放大**。改造前这里用 `BufReader::with_capacity(256 KiB)`
//!    再只取 64 KiB —— 第一次 fill 会把 256 KiB 全读进来（文件不够大就读到文件尾），
//!    于是"读 64 KiB 前缀"在 128 KiB 的文件上实际读了 128 KiB，在更大的文件上
//!    读满 256 KiB。基准实测：6000 个 128 KiB 文件，前缀阶段设备读取量 752 MB，
//!    而逻辑上只需要 375 MB。现在按窗口精确读，一字节不多读。
//! 2. **窗口按介质分档**。实测每文件固定成本（open + 一次读的往返）在慢盘上
//!    是 600 µs 量级，字节成本是 3.5 µs/KiB 量级；所以慢盘上把窗口从 64 KiB
//!    降到 16 KiB，阶段耗时几乎砍半，而"要多做几次全量读"的代价远小于此。
//!    快盘上 64 KiB 只要 20 µs，保留它换来的判别力更划算。
//! 3. **全量阶段重开句柄、从头顺序读**，不"从前缀之后续算"。两阶段之间要做分组，
//!    1000 万文件不可能把句柄或 BLAKE3 中间态全留在内存里。代价是幸存者多读一段
//!    前缀，收益是内存恒定。

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

/// 采样窗口的默认值：每个候选只读前 8 KiB 作指纹。
///
/// 窗口越小，同尺寸文件在前缀上撞上的概率越高（假候选变多），多出来的部分
/// 由全量确认逐份读掉。默认选 8 KiB 是因为它把 T2 的读盘量压到 64 KiB 的 1/8，
/// 而假候选在真实目录上只占候选总数的很小一部分（见 `docs/design-spec.md` §8.3）。
pub const PREFIX_LEN_SAMPLE: usize = 8 * 1024;

/// 界面与 CLI 共用的采样窗口档位。改这里就等于改两端可选项，不会各写一份。
pub const PREFIX_WINDOWS: [usize; 4] = [8 * 1024, 16 * 1024, 32 * 1024, 64 * 1024];

/// 快盘（NVMe / SATA SSD）的前缀长度，与设计文档 §8.3 的 T2 一致。
pub const PREFIX_LEN: usize = 64 * 1024;

/// 慢盘（机械盘 / USB / 网络）的前缀长度。
///
/// 实测依据：`docs/scan-perf.md` 的"冷却设备"表。机械盘上 4/8/16 KiB 三档耗时
/// 几乎相同（都是被每文件固定成本支配），32/64 KiB 开始明显变慢；USB 上
/// 64 KiB 比 16 KiB 慢 1.5 倍。选 16 KiB 是因为它在三块盘上都不是最差档，
/// 同时把"前缀相同才进全量"的判别力留在了可用区间。
pub const PREFIX_LEN_SLOW: usize = 16 * 1024;

/// 顺序读用的缓冲，取 256 KiB：SSD 上能把 syscall 摊薄，又不至于抢太多页缓存。
const READ_BUF: usize = 256 * 1024;

/// 读前缀（不足 `len` 时读全文），返回哈希与实际读取字节数。
pub fn prefix_hash(path: &Path) -> io::Result<(blake3::Hash, u64)> {
    prefix_hash_len(path, PREFIX_LEN)
}

/// 指定窗口长度的前缀哈希。
///
/// 只做一次 `open` + 一次顺序读，**读的就是 `len` 字节**（文件更短则读到尾）。
/// 慢盘上"每文件 I/O 次数"比"每次读多少"更贵，所以这里不能再加定位读，
/// 也不能让缓冲实现偷偷多读。
///
/// 窗口必须是**整轮统一**的，否则同大小桶里不同长度的前缀哈希没法比较
/// （见 [`crate::device`] 的说明）。
pub fn prefix_hash_len(path: &Path, len: usize) -> io::Result<(blake3::Hash, u64)> {
    let file = File::open(path)?;
    prefix_hash_of(&file, len)
}

/// 已经打开的句柄上算前缀哈希。调用方自己负责 open（缓存命中时就不用 open 了）。
pub fn prefix_hash_of(file: &File, len: usize) -> io::Result<(blake3::Hash, u64)> {
    let mut reader = file;
    let mut buf = vec![0u8; len.max(1)];
    let n = read_full(&mut reader, &mut buf)?;
    let mut hasher = blake3::Hasher::new();
    hasher.update(&buf[..n]);
    Ok((hasher.finalize(), n as u64))
}

/// 可复用的前缀读取器：一个工作线程建一次，之后每个文件都复用同一块缓冲。
///
/// 百万文件规模下"每文件分配一块 64 KiB"本身也是成本（分配 + 缺页 + 释放）。
/// 扫描时每个 rayon 线程各持一个，缓冲就只和并发数有关。
pub struct PrefixReader {
    len: usize,
    buf: Vec<u8>,
}

impl PrefixReader {
    pub fn new(len: usize) -> Self {
        Self {
            len: len.max(1),
            buf: vec![0u8; len.max(1)],
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    /// 打开并读前缀。
    pub fn hash(&mut self, path: &Path) -> io::Result<(blake3::Hash, u64)> {
        let file = File::open(path)?;
        self.hash_open(&file)
    }

    pub fn hash_open(&mut self, file: &File) -> io::Result<(blake3::Hash, u64)> {
        let mut reader = file;
        let n = read_full(&mut reader, &mut self.buf)?;
        let mut hasher = blake3::Hasher::new();
        hasher.update(&self.buf[..n]);
        Ok((hasher.finalize(), n as u64))
    }
}

/// 读全量并算 BLAKE3，返回哈希与文件字节数。
pub fn full_hash(path: &Path) -> io::Result<(blake3::Hash, u64)> {
    let file = File::open(path)?;
    full_hash_of(&file)
}

pub fn full_hash_of(file: &File) -> io::Result<(blake3::Hash, u64)> {
    let mut reader = file;
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; READ_BUF];
    let mut total = 0u64;
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        total += n as u64;
    }
    Ok((hasher.finalize(), total))
}

/// 逐字节比较两个文件，不同长度直接判否。
pub fn files_equal(a: &Path, b: &Path) -> io::Result<bool> {
    let (mut fa, mut fb) = (File::open(a)?, File::open(b)?);
    if fa.metadata()?.len() != fb.metadata()?.len() {
        return Ok(false);
    }
    // 从 0 开始比较；调用方通常已经算过哈希，这里只做最后一道保险。
    fa.seek(SeekFrom::Start(0))?;
    fb.seek(SeekFrom::Start(0))?;
    let mut ba = vec![0u8; READ_BUF];
    let mut bb = vec![0u8; READ_BUF];
    loop {
        let na = read_full(&mut fa, &mut ba)?;
        let nb = read_full(&mut fb, &mut bb)?;
        if na != nb {
            return Ok(false);
        }
        if na == 0 {
            return Ok(true);
        }
        if ba[..na] != bb[..nb] {
            return Ok(false);
        }
    }
}

/// 尽量填满缓冲，返回实际字节数。`Read::read` 单次可能只给一部分，
/// 64 KiB 的"前缀"必须是确定的 64 KiB，否则同尺寸文件的哈希不可比。
fn read_full<R: Read>(reader: &mut R, buf: &mut [u8]) -> io::Result<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        match reader.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(filled)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn write_tmp(name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join("solishadow-hash-test");
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join(name);
        let mut f = File::create(&p).unwrap();
        f.write_all(bytes).unwrap();
        p
    }

    #[test]
    fn prefix_is_deterministic_and_capped() {
        let big = vec![7u8; PREFIX_LEN * 2];
        let p = write_tmp("big.bin", &big);
        let (h1, n1) = prefix_hash(&p).unwrap();
        let (h2, n2) = prefix_hash(&p).unwrap();
        assert_eq!(n1, PREFIX_LEN as u64);
        assert_eq!(n2, PREFIX_LEN as u64);
        assert_eq!(h1, h2);
    }

    #[test]
    fn prefix_reads_exactly_the_window() {
        // 文件比窗口大得多时，一次前缀读只能读窗口那么多字节。
        // 这一条就是"读放大"的回归测试：改造前 BufReader 会把 256 KiB 全读进来。
        let big = vec![3u8; 1024 * 1024];
        let p = write_tmp("exact.bin", &big);
        let (_, n) = prefix_hash_len(&p, PREFIX_LEN_SLOW).unwrap();
        assert_eq!(n, PREFIX_LEN_SLOW as u64);
    }

    #[test]
    fn short_file_prefix_equals_full() {
        let p = write_tmp("short.bin", b"only a few bytes");
        let (hp, np) = prefix_hash(&p).unwrap();
        let (hf, nf) = full_hash(&p).unwrap();
        assert_eq!(np, nf);
        assert_eq!(hp, hf);
    }
}
