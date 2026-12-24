//! 哈希索引缓存：**同一个文件不重复算第二遍**。
//!
//! 记账键是 (路径, 大小, 修改时间)，命中即直接拿哈希：删完重复文件再扫一遍、
//! 或者隔天重扫同一批目录，前缀阶段就可以完全不读盘。
//!
//! ## 为什么同时存前缀哈希和全量哈希
//!
//! 默认档是"采样确认"，根本没有全量阶段。只存全量哈希的话命中恒为 0、回写也永远是空的。
//! 所以两条都存：
//!
//! * **前缀哈希**（连同它的窗口长度）让第二轮扫描在前缀阶段就命中，一个字节都不用读。
//!   窗口长度也存下来，是因为慢盘窗口 16 KiB、快盘 64 KiB，长度对不上的前缀哈希
//!   没法互相比，宁可退回去重读一次窗口。
//! * **全量哈希**只在真正跑过全量阶段时才有（采样档没有），所以库里用可空列
//!   `hash` 表示有无，不能拿"全 0"当哨兵。
//!
//! ## 存储层
//!
//! 落在 `solishadow-index`（SQLite）：表结构、覆盖索引、路径键归一都在那一层，
//! 这里只做三件事——命中记账、把 `SystemTime` 转交给存储层、把 IO 错误降级成
//! "这轮就当没有缓存"（索引坏了不该让扫描失败）。
//!
//! 键的归一化在存储层做：`C:\A` / `c:\a` / `\\?\C:\A` 是同一行。这一点是必须的——
//! 索引键曾经是原样路径，`Path::eq` 逐字节比较，于是"同一个文件夹换一种写法再扫"
//! 全部落空、命中 0，还在库里堆出重复条目。

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use solishadow_index::Store;

pub use solishadow_index::{Entry, Saved};

/// 索引句柄。打开失败（权限 / 磁盘满 / 库被占用）时退化为空索引：
/// 本轮全部当未命中，扫描照常进行。
pub struct Index {
    store: Option<Store>,
    path: PathBuf,
    hits: u64,
}

impl std::fmt::Debug for Index {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Index")
            .field("path", &self.path)
            .field("hits", &self.hits)
            .finish()
    }
}

impl Index {
    /// 打开（不存在就建）。只 open + prepare，不读全表。
    pub fn open(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let store = Store::open(&path).ok();
        Self {
            store,
            path,
            hits: 0,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// 库里现有多少条（磁盘上的现状）。
    pub fn len(&mut self) -> usize {
        self.store
            .as_mut()
            .and_then(|s| s.count().ok())
            .unwrap_or(0) as usize
    }

    pub fn is_empty(&mut self) -> bool {
        self.len() == 0
    }

    /// 本次运行命中的次数（不是历史累计）。
    pub fn hits(&self) -> u64 {
        self.hits
    }

    /// 命中就返回整条记录，并记一次 hit。
    ///
    /// 大小 / 修改时间由 [`Entry::matches`] 判定：时间戳缺失时退化为只看大小，
    /// 宁可多算一次，也不要拿着过期哈希去删文件。
    pub fn get(&mut self, path: &Path, size: u64, mtime: Option<SystemTime>) -> Option<Entry> {
        let hit = self
            .store
            .as_mut()
            .and_then(|s| s.get(path).ok().flatten())
            .filter(|e| e.matches(size, mtime));
        if hit.is_some() {
            self.hits += 1;
        }
        hit
    }

    /// 记下前缀哈希。同一份文件已有的全量哈希保留。
    pub fn put_prefix(
        &mut self,
        path: &Path,
        size: u64,
        mtime: Option<SystemTime>,
        prefix_len: usize,
        prefix: [u8; 32],
    ) {
        if let Some(s) = self.store.as_mut() {
            // 写失败只丢缓存，不影响这一轮的结论。
            let _ = s.put_prefix(path, size, mtime, prefix_len, prefix);
        }
    }

    /// 记下全量哈希。已经有的前缀哈希（同大小 / 同时间）一并保留。
    pub fn put_full(&mut self, path: &Path, size: u64, mtime: Option<SystemTime>, full: [u8; 32]) {
        if let Some(s) = self.store.as_mut() {
            let _ = s.put_full(path, size, mtime, full);
        }
    }

    /// 提交并返回现状（写了几行 / 库里多少条 / 索引文件多大）。
    ///
    /// 没有新增写入时也返回被命中行的真实文件大小与条数：界面上"索引大小"
    /// 之前拿的正是这个字节数，返回 0 会让一张 600 MB 的索引显示成「—」。
    pub fn save(&mut self) -> std::io::Result<Saved> {
        match self.store.as_mut() {
            Some(s) => s.save(),
            None => Ok(Saved::default()),
        }
    }

    /// 丢弃未提交的写入。
    pub fn rollback(&mut self) {
        if let Some(s) = self.store.as_mut() {
            s.rollback();
        }
    }

    /// 清空并删掉磁盘上的索引文件。
    pub fn clear(&mut self) -> std::io::Result<()> {
        self.hits = 0;
        match self.store.as_mut() {
            Some(s) => s.clear(),
            None => Ok(()),
        }
    }
}

/// 线程安全的共享句柄。每个候选文件都要点查一次，所以只在极短临界区里加锁。
pub type SharedIndex = std::sync::Arc<std::sync::Mutex<Index>>;

pub fn shared(path: impl Into<PathBuf>) -> SharedIndex {
    std::sync::Arc::new(std::sync::Mutex::new(Index::open(path)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{Duration, UNIX_EPOCH};

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "solishadow-index-{}-{tag}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn roundtrip() {
        let dir = scratch("roundtrip");
        let path = dir.join("index.db");

        let mut idx = Index::open(&path);
        let t = UNIX_EPOCH + Duration::new(1_700_000_000, 123);
        idx.put_prefix(Path::new("C:/a.jpg"), 10, Some(t), 16384, [7u8; 32]);
        idx.put_full(Path::new("C:/a.jpg"), 10, Some(t), [8u8; 32]);
        idx.put_prefix(Path::new("C:/b.jpg"), 20, None, 16384, [9u8; 32]);
        let saved = idx.save().unwrap();
        assert!(saved.rows >= 3);
        assert_eq!(saved.entries, 2);
        assert!(saved.bytes > 0);

        // 重新打开＝"重启后再扫"：命中必须还在，且窗口/大小对不上就不算命中。
        let mut back = Index::open(&path);
        assert_eq!(back.len(), 2);
        assert!(!back.is_empty());
        let a = back.get(Path::new("C:/a.jpg"), 10, Some(t)).unwrap();
        assert_eq!(a.prefix_len, 16384);
        assert_eq!(a.prefix, [7u8; 32]);
        assert_eq!(a.full, Some([8u8; 32]));
        let b = back.get(Path::new("C:/b.jpg"), 20, None).unwrap();
        assert_eq!(b.prefix, [9u8; 32]);
        assert_eq!(b.full, None);
        // 大小变了就不能命中
        assert!(back.get(Path::new("C:/b.jpg"), 21, None).is_none());
        assert_eq!(back.hits(), 2);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn put_full_keeps_prefix_and_vice_versa() {
        let dir = scratch("merge");
        let mut idx = Index::open(dir.join("index.db"));
        idx.put_prefix(Path::new("C:/x"), 5, None, 65536, [1u8; 32]);
        idx.put_full(Path::new("C:/x"), 5, None, [2u8; 32]);
        let e = idx.get(Path::new("C:/x"), 5, None).unwrap();
        assert_eq!(e.prefix_len, 65536);
        assert_eq!(e.prefix, [1u8; 32]);
        assert_eq!(e.full, Some([2u8; 32]));
        // 再写一次前缀不该把全量哈希冲掉
        idx.put_prefix(Path::new("C:/x"), 5, None, 65536, [1u8; 32]);
        assert_eq!(
            idx.get(Path::new("C:/x"), 5, None).unwrap().full,
            Some([2u8; 32])
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn clear_resets_hits_and_rows() {
        let dir = scratch("clear");
        let path = dir.join("index.db");
        let mut idx = Index::open(&path);
        idx.put_prefix(Path::new("C:/a.jpg"), 1, None, 16384, [1u8; 32]);
        idx.save().unwrap();
        let mut back = Index::open(&path);
        assert!(back.get(Path::new("C:/a.jpg"), 1, None).is_some());
        assert_eq!(back.hits(), 1);
        back.clear().unwrap();
        assert_eq!(back.len(), 0);
        assert_eq!(back.hits(), 0);
        assert!(back.get(Path::new("C:/a.jpg"), 1, None).is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unopenable_path_degrades_to_no_cache() {
        // 用一个目录当索引路径：建库必定失败，扫描仍要走完（这里只看不 panic、恒未命中）。
        let dir = scratch("bad");
        fs::create_dir_all(&dir).unwrap();
        let mut idx = Index::open(&dir);
        assert!(idx.get(Path::new("C:/a.jpg"), 1, None).is_none());
        idx.put_prefix(Path::new("C:/a.jpg"), 1, None, 16384, [1u8; 32]);
        assert_eq!(idx.save().unwrap().rows, 0);
        let _ = fs::remove_dir_all(&dir);
    }
}
