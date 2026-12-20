//! 哈希索引缓存：**同一个文件不重复算第二遍**。
//!
//! 记账键是 (路径, 大小, mtime 纳秒)，命中即直接拿全量 BLAKE3：
//! 删完重复文件再扫一遍、或者隔天重扫同一批目录，全量阶段读盘量可以接近 0。
//!
//! 为什么不用 SQLite：单机、单进程、几百万行、只做点查，二进制 append 格式
//! 已经够用，还能省掉一个 C 依赖。写盘走 `tmp + rename`，中途崩了只会丢缓存，
//! 不会留下半截文件。
//!
//! 格式：
//! ```text
//! "DUPIDX\0\0"                     8 字节 magic
//! u32 版本 = 1
//! 记录 × N：
//!   u32 path_len | path utf8
//!   u64 size
//!   i64 mtime_secs（i64::MIN 表示没有 mtime）
//!   u32 mtime_nanos
//!   [u8; 32] blake3
//! ```

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MAGIC: &[u8; 8] = b"DUPIDX\0\0";
const VERSION: u32 = 1;

#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub size: u64,
    pub mtime: Option<SystemTime>,
    pub hash: [u8; 32],
}

impl Entry {
    /// 大小与时间都对得上才算命中。时间戳缺失时退化为只看大小——
    /// 宁可多算一次，也不要拿着过期哈希去删文件。
    fn matches(&self, size: u64, mtime: Option<SystemTime>) -> bool {
        if self.size != size {
            return false;
        }
        match (self.mtime, mtime) {
            (Some(a), Some(b)) => a == b,
            _ => true,
        }
    }
}

pub struct Index {
    path: PathBuf,
    map: HashMap<PathBuf, Entry>,
    hits: u64,
    puts: u64,
    loaded_entries: u64,
}

impl std::fmt::Debug for Index {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Index")
            .field("path", &self.path)
            .field("entries", &self.map.len())
            .field("hits", &self.hits)
            .finish()
    }
}

impl Index {
    pub fn open(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let (map, loaded_entries) = match load(&path) {
            Ok(m) => {
                let n = m.len() as u64;
                (m, n)
            }
            Err(_) => (HashMap::new(), 0),
        };
        Self {
            path,
            map,
            hits: 0,
            puts: 0,
            loaded_entries,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// 本次运行命中的次数（不是历史累计）。
    pub fn hits(&self) -> u64 {
        self.hits
    }

    /// 启动时从磁盘读进来的条数。
    pub fn loaded_entries(&self) -> u64 {
        self.loaded_entries
    }

    /// 命中就返回全量哈希，并记一次 hit。
    pub fn get(&mut self, path: &Path, size: u64, mtime: Option<SystemTime>) -> Option<[u8; 32]> {
        let hit = self
            .map
            .get(path)
            .filter(|e| e.matches(size, mtime))
            .map(|e| e.hash);
        if hit.is_some() {
            self.hits += 1;
        }
        hit
    }

    pub fn put(&mut self, path: &Path, size: u64, mtime: Option<SystemTime>, hash: [u8; 32]) {
        if self
            .map
            .get(path)
            .map(|e| e.hash == hash)
            .unwrap_or(false)
        {
            return;
        }
        self.puts += 1;
        self.map.insert(
            path.to_path_buf(),
            Entry {
                size,
                mtime,
                hash,
            },
        );
    }

    /// 落盘。返回写入字节数；没有变化就直接返回 0，省一次 IO。
    pub fn save(&mut self) -> io::Result<u64> {
        if self.puts == 0 {
            return Ok(0);
        }
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = self.path.with_extension("tmp");
        {
            let f = File::create(&tmp)?;
            let mut w = BufWriter::new(f);
            w.write_all(MAGIC)?;
            w.write_all(&VERSION.to_le_bytes())?;
            for (path, e) in &self.map {
                let bytes = path.to_string_lossy();
                let bytes = bytes.as_bytes();
                w.write_all(&(bytes.len() as u32).to_le_bytes())?;
                w.write_all(bytes)?;
                w.write_all(&e.size.to_le_bytes())?;
                let (secs, nanos) = split_time(e.mtime);
                w.write_all(&secs.to_le_bytes())?;
                w.write_all(&nanos.to_le_bytes())?;
                w.write_all(&e.hash)?;
            }
            w.flush()?;
        }
        let len = fs::metadata(&tmp)?.len();
        fs::rename(&tmp, &self.path)?;
        self.puts = 0;
        Ok(len)
    }

    /// 清空并删掉磁盘上的索引。
    pub fn clear(&mut self) -> io::Result<()> {
        self.map.clear();
        self.hits = 0;
        self.loaded_entries = 0;
        self.puts = 0;
        match fs::remove_file(&self.path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
    }
}

/// 线程安全的共享句柄。每个候选文件都要点查一次，所以只在极短临界区里加锁。
pub type SharedIndex = std::sync::Arc<Mutex<Index>>;

pub fn shared(path: impl Into<PathBuf>) -> SharedIndex {
    std::sync::Arc::new(Mutex::new(Index::open(path)))
}

fn split_time(t: Option<SystemTime>) -> (i64, u32) {
    match t {
        None => (i64::MIN, 0),
        Some(t) => match t.duration_since(UNIX_EPOCH) {
            Ok(d) => (d.as_secs() as i64, d.subsec_nanos()),
            Err(e) => {
                // 早于 1970 的怪时间戳：存负数秒。
                let d = e.duration();
                (-(d.as_secs() as i64) - 1, d.subsec_nanos())
            }
        },
    }
}

fn join_time(secs: i64, nanos: u32) -> Option<SystemTime> {
    if secs == i64::MIN {
        return None;
    }
    let t = if secs >= 0 {
        UNIX_EPOCH + Duration::new(secs as u64, nanos)
    } else {
        UNIX_EPOCH - Duration::new((-secs - 1) as u64, nanos)
    };
    Some(t)
}

fn load(path: &Path) -> io::Result<HashMap<PathBuf, Entry>> {
    let f = File::open(path)?;
    let mut r = BufReader::new(f);
    let mut magic = [0u8; 8];
    r.read_exact(&mut magic)?;
    if &magic != MAGIC {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "bad magic"));
    }
    let mut ver = [0u8; 4];
    r.read_exact(&mut ver)?;
    if u32::from_le_bytes(ver) != VERSION {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "bad version"));
    }

    let mut map = HashMap::new();
    loop {
        let mut len = [0u8; 4];
        match r.read_exact(&mut len) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(e),
        }
        let n = u32::from_le_bytes(len) as usize;
        if n == 0 || n > 32 * 1024 {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "bad path len"));
        }
        let mut pb = vec![0u8; n];
        r.read_exact(&mut pb)?;
        let path = PathBuf::from(String::from_utf8_lossy(&pb).to_string());

        let mut b8 = [0u8; 8];
        r.read_exact(&mut b8)?;
        let size = u64::from_le_bytes(b8);
        let mut b4 = [0u8; 4];
        r.read_exact(&mut b8)?;
        let secs = i64::from_le_bytes(b8);
        r.read_exact(&mut b4)?;
        let nanos = u32::from_le_bytes(b4);
        let mut hash = [0u8; 32];
        r.read_exact(&mut hash)?;

        map.insert(
            path,
            Entry {
                size,
                mtime: join_time(secs, nanos),
                hash,
            },
        );
    }
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn roundtrip() {
        let dir = std::env::temp_dir().join("dupfind-index-test");
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("index.bin");

        let mut idx = Index::open(&path);
        let t = UNIX_EPOCH + Duration::new(1_700_000_000, 123);
        idx.put(Path::new("C:/a.jpg"), 10, Some(t), [7u8; 32]);
        idx.put(Path::new("C:/b.jpg"), 20, None, [9u8; 32]);
        let bytes = idx.save().unwrap();
        assert!(bytes > 40);

        let mut back = Index::open(&path);
        assert_eq!(back.len(), 2);
        assert_eq!(back.get(Path::new("C:/a.jpg"), 10, Some(t)), Some([7u8; 32]));
        assert_eq!(back.get(Path::new("C:/b.jpg"), 20, None), Some([9u8; 32]));
        // 大小变了就不能命中
        assert_eq!(back.get(Path::new("C:/b.jpg"), 21, None), None);
        assert_eq!(back.hits(), 2);
    }
}
