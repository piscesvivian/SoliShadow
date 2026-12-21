//! 读字节与算哈希。项目里唯一的磁盘读取入口。
//!
//! 两个决定值得写下来：
//!
//! 1. **前缀 64 KiB 不是为了省那 64 KiB**，而是为了让全量读取量下降几个数量级：
//!    只有前缀撞上的文件才需要读完整份。
//! 2. **全量阶段重开句柄、从头顺序读**，不"从前缀之后续算"。原因是两阶段之间要做分组，
//!    1000 万文件不可能把句柄或 BLAKE3 中间态（每份约 1.8 KiB）全留在内存里。
//!    fclones 也是这个做法。代价是幸存者多读 64 KiB，收益是内存恒定。

use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

/// 前缀长度，与设计文档 §8.3 的 T2 一致。
pub const PREFIX_LEN: usize = 64 * 1024;

/// 顺序读用的缓冲，取 256 KiB：SSD 上能把 syscall 摊薄，又不至于抢太多页缓存。
const READ_BUF: usize = 256 * 1024;

/// 读前缀（不足 `len` 时读全文），返回哈希与实际读取字节数。
pub fn prefix_hash(path: &Path) -> io::Result<(blake3::Hash, u64)> {
    prefix_hash_len(path, PREFIX_LEN)
}

/// 指定窗口长度的前缀哈希。
///
/// 慢盘（USB / 网络盘）上整轮窗口会缩到 32 KiB：一次 open + read 的固定成本
/// 高，少读一半比多读一半更划算。窗口必须是**整轮统一**的，否则同大小桶里
/// 不同长度的前缀哈希没法比较（见 [`crate::device`] 的说明）。
pub fn prefix_hash_len(path: &Path, len: usize) -> io::Result<(blake3::Hash, u64)> {
    let file = File::open(path)?;
    let mut reader = BufReader::with_capacity(READ_BUF, file);
    let mut buf = vec![0u8; len.max(1)];
    let n = read_full(&mut reader, &mut buf)?;
    let mut hasher = blake3::Hasher::new();
    hasher.update(&buf[..n]);
    Ok((hasher.finalize(), n as u64))
}

/// 读全量并算 BLAKE3，返回哈希与文件字节数。
pub fn full_hash(path: &Path) -> io::Result<(blake3::Hash, u64)> {
    let file = File::open(path)?;
    let mut reader = BufReader::with_capacity(READ_BUF, file);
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
        let dir = std::env::temp_dir().join("dupfind-hash-test");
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
    fn short_file_prefix_equals_full() {
        let p = write_tmp("short.bin", b"only a few bytes");
        let (hp, np) = prefix_hash(&p).unwrap();
        let (hf, nf) = full_hash(&p).unwrap();
        assert_eq!(np, nf);
        assert_eq!(hp, hf);
    }
}
