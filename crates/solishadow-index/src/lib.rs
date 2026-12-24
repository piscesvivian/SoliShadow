//! 哈希索引的**存储层**：一张 `files` 表 + 四个索引，SQLite（bundled）。
//!
//! ## 为什么是 SQLite（选型见 `tools/index-bench`）
//!
//! 百万行、单机、多进程重开：SQLite 的冷启动只 open + prepare，不把全表读进内存，
//! 常驻内存由 `cache_size` 封顶；二进制 append 方案要在启动时反序列化整份文件，
//! 冷启动与内存占用都随行数线性涨。基准结论与数字留在 `tools/index-bench`。
//!
//! ## 表结构与查询口径（沿用 `tools/index-bench/src/sqlite_store.rs`）
//!
//! ```text
//! files(id INTEGER PRIMARY KEY, size, path, dir, ext, mtime, prefix_len, prefix, hash)
//!   idx_path UNIQUE(path)  —— 点查（每个候选文件一次）
//!   idx_size (size)        —— 同尺寸分组：GROUP BY size HAVING COUNT(*)>1
//!   idx_dir  (dir)         —— 目录前缀：dir >= ? AND dir < ?，前缀上界=末字节+1
//!   idx_ext  (ext)         —— 扩展名：ext = ?
//! ```
//!
//! **不用 LIKE，也不做 `%ext` 这种前后通配**：目录筛选是区间扫描、扩展名是等值，
//! 两者都能走覆盖索引（`EXPLAIN QUERY PLAN` 里是 `USING COVERING INDEX`，见测试）。
//!
//! 唯一的例外是点查：它要取回 `prefix` / `hash` 两列 32 字节的哈希，做成覆盖索引
//! 等于把整行再存一份（百万行多 70 MB），所以走 `idx_path` 的索引定位 + 一次表取。
//!
//! ## 键的口径：`normalize()` 是这一层的核心约定
//!
//! `path` 列存的是**归一化后**的路径，不是枚举出来的原样字符串。Windows 上同一个
//! 文件可以有多种写法（盘符大小写、`/` 与 `\`、`\\?\` 长路径前缀、重复分隔符），
//! 而 `Path::eq` 是逐字节比较：原样存会让"同一个文件夹第二次扫描"全部落空，
//! 还会在表里堆出同一文件的第二条、第三条记录。归一化规则：
//!
//! 1. 去掉 `\\?\`（以及 `\\?\UNC\` → `\\`）长路径前缀；
//! 2. `/` 统一成 `\`，折叠连续分隔符；
//! 3. ASCII 小写（非 ASCII 原样保留：中文文件名不受影响）；
//! 4. 去掉尾部 `\`，但保留 `c:\` 这种根。
//!
//! 索引只做缓存用途，取回的路径不用于展示（界面用枚举出来的原样路径）。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, ErrorCode, OptionalExtension, params};

/// `mtime` 列里的哨兵：这条记录不知道修改时间。
const NO_MTIME: i64 = i64::MIN;

/// 建表 + 建索引。`IF NOT EXISTS`：老库打开时只补缺，不重建。
const SCHEMA: &str = "\
CREATE TABLE IF NOT EXISTS files(
    id         INTEGER PRIMARY KEY,
    size       INTEGER NOT NULL,
    path       TEXT    NOT NULL,
    dir        TEXT    NOT NULL,
    ext        TEXT    NOT NULL,
    mtime      INTEGER NOT NULL,
    prefix_len INTEGER NOT NULL,
    prefix     BLOB    NOT NULL,
    hash       BLOB
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_path ON files(path);
CREATE INDEX IF NOT EXISTS idx_size ON files(size);
CREATE INDEX IF NOT EXISTS idx_dir  ON files(dir);
CREATE INDEX IF NOT EXISTS idx_ext  ON files(ext);
";

/// 点查：一条候选文件一次。`path` 归一化后唯一。
const GET_SQL: &str = "SELECT size, mtime, prefix_len, prefix, hash FROM files WHERE path = ?1";

/// 写入 / 合并。
///
/// 前缀和全量哈希分两步算（T2 只有前缀，T3 才有全量），所以两条路都要"只覆盖自己那一半"：
/// `prefix_len = 0` 的写入表示"这次没带前缀哈希"，`hash` 为 NULL 表示"这次没带全量哈希"。
const PUT_SQL: &str = "\
INSERT INTO files(size, path, dir, ext, mtime, prefix_len, prefix, hash)
VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
ON CONFLICT(path) DO UPDATE SET
    size       = excluded.size,
    dir        = excluded.dir,
    ext        = excluded.ext,
    mtime      = excluded.mtime,
    prefix_len = CASE WHEN excluded.prefix_len = 0 THEN files.prefix_len ELSE excluded.prefix_len END,
    prefix     = CASE WHEN excluded.prefix_len = 0 THEN files.prefix   ELSE excluded.prefix     END,
    hash       = COALESCE(excluded.hash, files.hash)";

/// 同尺寸候选：`idx_size` 上的覆盖索引扫描。
const SOLISHADOW_SIZES_SQL: &str =
    "SELECT COUNT(*) FROM (SELECT size FROM files GROUP BY size HAVING COUNT(*) > 1)";

/// 目录前缀：区间扫描，不用 LIKE。
const DIR_SQL: &str = "SELECT COUNT(*) FROM files WHERE dir >= ?1 AND dir < ?2";

/// 扩展名：等值。
const EXT_SQL: &str = "SELECT COUNT(*) FROM files WHERE ext = ?1";

/// 一条索引记录。`mtime == None` 与库里缺失时间戳等价（宁可多算一次，也不用过期哈希删文件）。
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub size: u64,
    pub mtime: Option<SystemTime>,
    /// 前缀哈希对应的窗口长度；0 表示这条记录还没算过前缀哈希。
    pub prefix_len: u32,
    pub prefix: [u8; 32],
    /// 全量哈希；`None` 表示只算过前缀（采样确认档的产物）。
    pub full: Option<[u8; 32]>,
}

impl Entry {
    /// 大小与时间都对得上才算命中。时间戳缺失时退化为只看大小。
    pub fn matches(&self, size: u64, mtime: Option<SystemTime>) -> bool {
        if self.size != size {
            return false;
        }
        match (self.mtime, mtime) {
            (Some(a), Some(b)) => a == b,
            _ => true,
        }
    }
}

/// 一次落盘的结果：写了几行、库里现在多少条、索引文件多大。
#[derive(Clone, Copy, Debug, Default)]
pub struct Saved {
    pub rows: u64,
    pub entries: u64,
    pub bytes: u64,
}

/// 索引库。**不是**线程安全类型：调用方用一个互斥量包住（见 `solishadow-core::index`）。
///
/// 未提交的写入在 `Store` 被丢弃时由 SQLite 回滚（连接关闭即回滚），
/// 所以"扫描中途被杀"只会丢掉这一轮还没落盘的条目，不会留下半截库。
pub struct Store {
    conn: Connection,
    path: PathBuf,
    /// 一次扫描的写入包在一个事务里提交：逐行自动提交在百万文件上是几十秒的纯 IO。
    in_tx: bool,
    dirty: u64,
}

impl std::fmt::Debug for Store {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Store")
            .field("path", &self.path)
            .field("dirty", &self.dirty)
            .finish()
    }
}

impl Store {
    /// 打开（不存在就建）。启动路径上只做：open → 建表（无则建）→ prepare。
    ///
    /// 不做任何全表读取，所以百万行库的冷启动与空库同量级。
    pub fn open(path: impl Into<PathBuf>) -> io::Result<Self> {
        let path = path.into();
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        match Self::build(&path) {
            Ok(s) => Ok(s),
            // 文件在但不是 SQLite（旧版二进制索引 / 半截文件）：索引是缓存，
            // 删掉重建比兼容两套格式便宜得多。
            Err(e) if is_not_a_database(&e) => {
                let _ = fs::remove_file(&path);
                Self::build(&path).map_err(sql_err)
            }
            Err(e) => Err(sql_err(e)),
        }
    }

    fn build(path: &Path) -> rusqlite::Result<Self> {
        let conn = configure(path)?;
        conn.execute_batch(SCHEMA)?;
        // 先把常用语句编译好：扫描途中就不再付 SQL 编译成本。
        for sql in [GET_SQL, PUT_SQL, SOLISHADOW_SIZES_SQL, EXT_SQL] {
            conn.prepare_cached(sql)?;
        }
        Ok(Self {
            conn,
            path: path.to_path_buf(),
            in_tx: false,
            dirty: 0,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// 点查。键是 [`normalize`] 之后的路径；大小 / 时间由调用方用 [`Entry::matches`] 比。
    pub fn get(&mut self, path: &Path) -> io::Result<Option<Entry>> {
        let key = normalize(&path.to_string_lossy());
        let mut stmt = self.conn.prepare_cached(GET_SQL).map_err(sql_err)?;
        let row = stmt
            .query_row(params![key], |r| {
                let size: i64 = r.get(0)?;
                let mtime: i64 = r.get(1)?;
                let prefix_len: i64 = r.get(2)?;
                let prefix: Vec<u8> = r.get(3)?;
                let hash: Option<Vec<u8>> = r.get(4)?;
                Ok(Entry {
                    size: size.max(0) as u64,
                    mtime: join_time(mtime),
                    prefix_len: prefix_len.max(0) as u32,
                    prefix: fixed32(&prefix),
                    full: hash.as_deref().map(fixed32),
                })
            })
            .optional()
            .map_err(sql_err)?;
        Ok(row)
    }

    /// 记下前缀哈希（同一份文件已有的全量哈希保留）。
    pub fn put_prefix(
        &mut self,
        path: &Path,
        size: u64,
        mtime: Option<SystemTime>,
        prefix_len: usize,
        prefix: [u8; 32],
    ) -> io::Result<()> {
        self.put(path, size, mtime, prefix_len as u32, &prefix, None)
    }

    /// 记下全量哈希（已有的前缀哈希保留）。
    pub fn put_full(
        &mut self,
        path: &Path,
        size: u64,
        mtime: Option<SystemTime>,
        full: [u8; 32],
    ) -> io::Result<()> {
        // prefix_len = 0：这次不带前缀哈希，别把库里那份冲掉。
        self.put(path, size, mtime, 0, &[0u8; 32], Some(full))
    }

    fn put(
        &mut self,
        path: &Path,
        size: u64,
        mtime: Option<SystemTime>,
        prefix_len: u32,
        prefix: &[u8; 32],
        full: Option<[u8; 32]>,
    ) -> io::Result<()> {
        self.begin()?;
        let key = normalize(&path.to_string_lossy());
        let dir = dir_of(&key);
        let ext = ext_of(&key);
        {
            let mut stmt = self.conn.prepare_cached(PUT_SQL).map_err(sql_err)?;
            stmt.execute(params![
                size as i64,
                key,
                dir,
                ext,
                split_time(mtime),
                prefix_len as i64,
                &prefix[..],
                full.as_ref().map(|h| &h[..]),
            ])
            .map_err(sql_err)?;
        }
        self.dirty += 1;
        Ok(())
    }

    fn begin(&mut self) -> io::Result<()> {
        if self.in_tx {
            return Ok(());
        }
        self.conn.execute_batch("BEGIN IMMEDIATE").map_err(sql_err)?;
        self.in_tx = true;
        Ok(())
    }

    /// 提交并返回现状。没有写入就不碰磁盘（第二次全命中的扫描完全不产生写 IO）。
    pub fn save(&mut self) -> io::Result<Saved> {
        let mut saved = Saved::default();
        if self.in_tx && self.dirty > 0 {
            self.conn.execute_batch("COMMIT").map_err(sql_err)?;
            self.in_tx = false;
            saved.rows = self.dirty;
            self.dirty = 0;
        }
        saved.entries = self.count()?;
        saved.bytes = self.file_bytes();
        Ok(saved)
    }

    /// 丢掉未提交的写入（已提交的内容不受影响）。
    pub fn rollback(&mut self) {
        if self.in_tx {
            let _ = self.conn.execute_batch("ROLLBACK");
            self.in_tx = false;
            self.dirty = 0;
        }
    }

    /// 库里现在多少条。
    pub fn count(&mut self) -> io::Result<u64> {
        let n: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM files", [], |r| r.get(0))
            .map_err(sql_err)?;
        Ok(n.max(0) as u64)
    }

    /// 索引文件字节数（磁盘现状，不是内存里的估算）。
    pub fn file_bytes(&self) -> u64 {
        fs::metadata(&self.path).map(|m| m.len()).unwrap_or(0)
    }

    /// 清空：优先连库文件一起删掉再建一个空库；删不掉（还有别的连接开着）就
    /// `DELETE` + `VACUUM` 让文件缩回去。
    ///
    /// 只 `DELETE FROM` 的话文件大小不会回落（SQLite 不自动 VACUUM），
    /// 「已清空 0 条」与「索引大小 96 MB」挂在同一张卡上会自相矛盾。
    pub fn clear(&mut self) -> io::Result<()> {
        self.rollback();
        // 用一个内存库顶住字段，好让旧连接（及其文件句柄）在这里被 drop。
        let placeholder = Connection::open_in_memory().map_err(sql_err)?;
        let old = std::mem::replace(&mut self.conn, placeholder);
        drop(old);

        let removed = match fs::remove_file(&self.path) {
            Ok(()) => true,
            Err(e) if e.kind() == io::ErrorKind::NotFound => true,
            // 另一个进程 / 上一个扫描句柄还开着：换成清空内容再压缩。
            Err(_) => false,
        };
        self.conn = if removed {
            // 崩溃留下的旁文件也一并收拾：主库都没了，它们只会挡路。
            for suffix in ["-journal", "-wal", "-shm"] {
                let mut side = self.path.clone().into_os_string();
                side.push(suffix);
                let _ = fs::remove_file(PathBuf::from(side));
            }
            Self::build(&self.path).map_err(sql_err)?.into_conn()
        } else {
            let conn = Self::build(&self.path).map_err(sql_err)?.into_conn();
            conn.execute_batch("DELETE FROM files").map_err(sql_err)?;
            // 拿不到排他锁时不强求：条目已经清空，只是文件暂时还占着旧大小。
            let _ = conn.execute_batch("VACUUM");
            conn
        };
        self.in_tx = false;
        self.dirty = 0;
        Ok(())
    }

    fn into_conn(self) -> Connection {
        self.conn
    }

    // ── 选型阶段的三个查询（覆盖索引 / 无 LIKE）─────────────────────────

    /// 有多少个尺寸桶里不止一个文件（`GROUP BY size HAVING COUNT(*)>1`）。
    ///
    /// 覆盖索引 `idx_size`：百万行上只扫索引、不回表。
    pub fn dup_size_groups(&mut self) -> io::Result<u64> {
        let n: i64 = self
            .conn
            .prepare_cached(SOLISHADOW_SIZES_SQL)
            .map_err(sql_err)?
            .query_row([], |r| r.get(0))
            .map_err(sql_err)?;
        Ok(n.max(0) as u64)
    }

    /// 目录前缀下有多少条记录。区间 `[p, upper(p))` 与 `starts_with(p)` 等价。
    ///
    /// 传入的前缀会先归一化，所以 `D:/Photos`、`d:\photos\`、`\\?\D:\Photos` 都能对上。
    pub fn count_under_dir(&mut self, prefix: &str) -> io::Result<u64> {
        let lower = normalize_prefix(prefix);
        let Some(upper) = prefix_upper(&lower) else {
            return Ok(0);
        };
        let n: i64 = self
            .conn
            .prepare_cached(DIR_SQL)
            .map_err(sql_err)?
            .query_row(params![lower, upper], |r| r.get(0))
            .map_err(sql_err)?;
        Ok(n.max(0) as u64)
    }

    /// 某个扩展名有多少条记录（等值，`idx_ext` 覆盖）。
    pub fn count_ext(&mut self, ext: &str) -> io::Result<u64> {
        let ext = ext.trim_start_matches('.').to_ascii_lowercase();
        let n: i64 = self
            .conn
            .prepare_cached(EXT_SQL)
            .map_err(sql_err)?
            .query_row(params![ext], |r| r.get(0))
            .map_err(sql_err)?;
        Ok(n.max(0) as u64)
    }
}

// ── 路径口径 ────────────────────────────────────────────────────────────

/// 把任意写法的路径归一化成索引键。规则见模块注释。
pub fn normalize(path: &str) -> String {
    // 长路径前缀：`\\?\C:\a` 与 `C:\a` 是同一个文件；`\\?\UNC\srv\share` 是网络路径。
    let body = if let Some(rest) = path.strip_prefix(r"\\?\UNC\") {
        return normalize(&format!(r"\\{rest}"));
    } else if let Some(rest) = path.strip_prefix(r"\\?\") {
        rest
    } else {
        path
    };

    // UNC 的双反斜杠是根的一部分，不能当重复分隔符折叠掉。
    let (head, tail) = match body.strip_prefix(r"\\") {
        Some(rest) => (r"\\", rest),
        None => ("", body),
    };
    let mut out = String::with_capacity(body.len());
    out.push_str(head);
    let mut prev_sep = !head.is_empty();
    for ch in tail.chars() {
        let ch = if ch == '/' { '\\' } else { ch };
        if ch == '\\' {
            // 连续分隔符折叠成一个
            if prev_sep && !out.is_empty() {
                continue;
            }
            prev_sep = true;
        } else {
            prev_sep = false;
        }
        out.push(ch.to_ascii_lowercase());
    }
    // 尾分隔符：去掉，但 `c:\` 要留
    while out.len() > 1 && out.ends_with('\\') && !out.ends_with(":\\") {
        out.pop();
    }
    out
}

/// 目录前缀的写法：与 [`normalize`] 相同，但**保留**调用方写的尾分隔符。
///
/// `c:\synth\a3\` 与 `c:\synth\a3` 作为"目录前缀"不是一回事：前者只算子树，
/// 后者会把 `a30` / `a3x` 也算进来。区间查询必须尊重调用方的这个意图。
fn normalize_prefix(prefix: &str) -> String {
    let keep_tail = prefix.ends_with(['\\', '/']);
    let mut key = normalize(prefix);
    if keep_tail && !key.ends_with('\\') {
        key.push('\\');
    }
    key
}

/// 前缀的区间上界：末字节 +1（`[p, upper)` 与 `starts_with(p)` 等价）。
pub fn prefix_upper(prefix: &str) -> Option<String> {
    let mut b = prefix.as_bytes().to_vec();
    while let Some(last) = b.last_mut() {
        if *last < 0xFF {
            *last += 1;
            return String::from_utf8(b).ok();
        }
        b.pop();
    }
    None
}

/// 目录列：键里最后一个分隔符之前的部分；根下的文件取 `c:`。
fn dir_of(key: &str) -> String {
    match key.rfind('\\') {
        Some(0) => key[..1].to_string(),
        Some(ix) => key[..ix].to_string(),
        None => String::new(),
    }
}

/// 扩展名列：小写、不带点；没有扩展名就是空串。
fn ext_of(key: &str) -> String {
    let name = key.rsplit('\\').next().unwrap_or(key);
    match name.rfind('.') {
        Some(0) | None => String::new(),
        Some(ix) => name[ix + 1..].to_string(),
    }
}

// ── 时间与定长哈希 ──────────────────────────────────────────────────────

fn split_time(t: Option<SystemTime>) -> i64 {
    match t {
        None => NO_MTIME,
        // 统一存纳秒：两种枚举路径（目录遍历 / `$MFT`）都是 100 ns 粒度，
        // 换算成纳秒是精确的，比较时不会因为"秒级截断"假命中。
        Some(t) => match t.duration_since(UNIX_EPOCH) {
            Ok(d) => d.as_nanos() as i64,
            Err(e) => -(e.duration().as_nanos() as i64),
        },
    }
}

fn join_time(nanos: i64) -> Option<SystemTime> {
    if nanos == NO_MTIME {
        return None;
    }
    let d = Duration::from_nanos(nanos.unsigned_abs());
    Some(if nanos >= 0 {
        UNIX_EPOCH + d
    } else {
        UNIX_EPOCH - d
    })
}

fn fixed32(bytes: &[u8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    let n = bytes.len().min(32);
    out[..n].copy_from_slice(&bytes[..n]);
    out
}

fn configure(path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    // 缓存封顶 8 MiB：百万行的点查靠页缓存，但常驻内存要有上限。
    conn.execute_batch(
        "PRAGMA cache_size = -8192;
         PRAGMA synchronous = NORMAL;
         PRAGMA temp_store = MEMORY;",
    )?;
    Ok(conn)
}

fn is_not_a_database(e: &rusqlite::Error) -> bool {
    matches!(
        e,
        rusqlite::Error::SqliteFailure(f, _)
            if f.code == ErrorCode::NotADatabase || f.code == ErrorCode::DatabaseCorrupt
    )
}

fn sql_err(e: rusqlite::Error) -> io::Error {
    io::Error::other(format!("索引库：{e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection as RawConn;

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "solishadow-index-store-{}-{tag}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn at(secs: u64, nanos: u32) -> Option<SystemTime> {
        Some(UNIX_EPOCH + Duration::new(secs, nanos))
    }

    #[test]
    fn roundtrip_across_reopen() {
        let dir = scratch("roundtrip");
        let path = dir.join("index.db");
        let t = at(1_700_000_000, 123_456_700);

        let mut store = Store::open(&path).unwrap();
        store
            .put_prefix(Path::new(r"C:\a.jpg"), 10, t, 65_536, [7u8; 32])
            .unwrap();
        store.put_full(Path::new(r"C:\a.jpg"), 10, t, [8u8; 32]).unwrap();
        store
            .put_prefix(Path::new(r"C:\b.jpg"), 20, None, 16_384, [9u8; 32])
            .unwrap();
        let saved = store.save().unwrap();
        assert_eq!(saved.rows, 3, "三次写入");
        assert_eq!(saved.entries, 2);
        assert!(saved.bytes > 0);
        drop(store);

        // 重开：不读全表也能点查（这就是"冷启动只 open + prepare"）
        let mut back = Store::open(&path).unwrap();
        assert_eq!(back.count().unwrap(), 2);
        let a = back.get(Path::new(r"C:\a.jpg")).unwrap().unwrap();
        assert_eq!(a.size, 10);
        assert_eq!(a.mtime, t);
        assert_eq!(a.prefix_len, 65_536);
        assert_eq!(a.prefix, [7u8; 32]);
        assert_eq!(a.full, Some([8u8; 32]));
        let b = back.get(Path::new(r"C:\b.jpg")).unwrap().unwrap();
        assert_eq!(b.prefix, [9u8; 32]);
        assert_eq!(b.full, None);
        assert!(!b.matches(21, None), "大小变了就不算命中");
        assert!(back.get(Path::new(r"C:\nope.jpg")).unwrap().is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn prefix_and_full_merge_on_the_same_row() {
        let dir = scratch("merge");
        let path = dir.join("index.db");
        let mut store = Store::open(&path).unwrap();
        store
            .put_prefix(Path::new(r"C:\x"), 5, None, 16_384, [1u8; 32])
            .unwrap();
        store.put_full(Path::new(r"C:\x"), 5, None, [2u8; 32]).unwrap();
        let e = store.get(Path::new(r"C:\x")).unwrap().unwrap();
        assert_eq!(e.prefix_len, 16_384);
        assert_eq!(e.prefix, [1u8; 32]);
        assert_eq!(e.full, Some([2u8; 32]));
        assert_eq!(store.count().unwrap(), 1, "两次写入只能是一行");
        // 再写一次前缀不该把全量哈希冲掉
        store
            .put_prefix(Path::new(r"C:\x"), 5, None, 16_384, [1u8; 32])
            .unwrap();
        assert_eq!(
            store.get(Path::new(r"C:\x")).unwrap().unwrap().full,
            Some([2u8; 32])
        );
        let _ = fs::remove_dir_all(&dir);
    }

    /// 同一份文件的不同写法必须落在同一行：这是"第二次扫描命中 0"的根因回归。
    #[test]
    fn path_spellings_share_one_row() {
        let dir = scratch("spelling");
        let path = dir.join("index.db");
        let mut store = Store::open(&path).unwrap();
        store
            .put_prefix(
                Path::new(r"C:\Users\me\Photos\a.JPG"),
                9,
                None,
                16_384,
                [3u8; 32],
            )
            .unwrap();
        for spelling in [
            r"c:\users\me\photos\a.jpg",
            r"C:/Users/me/Photos/a.JPG",
            r"\\?\C:\Users\me\Photos\a.JPG",
            r"C:\Users\me\Photos\a.JPG\",
            r"C:\Users//me\Photos\a.JPG",
        ] {
            assert!(
                store.get(Path::new(spelling)).unwrap().is_some(),
                "写法 {spelling} 应当命中同一行"
            );
        }
        assert_eq!(store.count().unwrap(), 1, "不能给同一份文件堆出多行");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn normalize_rules() {
        assert_eq!(normalize(r"C:\A\B"), r"c:\a\b");
        assert_eq!(normalize("C:/A/B/"), r"c:\a\b");
        assert_eq!(normalize(r"C:\A\\B"), r"c:\a\b");
        assert_eq!(normalize(r"\\?\C:\A"), r"c:\a");
        assert_eq!(normalize(r"\\?\UNC\srv\share\a"), r"\\srv\share\a");
        assert_eq!(normalize(r"C:\"), r"c:\", "卷根不能被剥成 c:");
        assert_eq!(normalize(r"D:\照片\封面.JPG"), r"d:\照片\封面.jpg");
        // 前缀上界：末字节 +1，与 starts_with 等价
        assert_eq!(prefix_upper(r"c:\a\"), Some(r"c:\a]".to_string()));
        assert_eq!(prefix_upper("c:\\a"), Some("c:\\b".to_string()));
        assert_eq!(prefix_upper("\u{10FFFF}"), None, "全 0xFF 没有上界");
    }

    #[test]
    fn dir_and_ext_columns_come_from_the_key() {
        assert_eq!(dir_of(r"c:\a\b\c.jpg"), r"c:\a\b");
        assert_eq!(dir_of(r"c:\a.jpg"), "c:");
        assert_eq!(ext_of(r"c:\a\b\c.tar.gz"), "gz");
        assert_eq!(ext_of(r"c:\a\b\noext"), "");
        assert_eq!(ext_of(r"c:\a\b\.hidden"), "", "点开头不算扩展名");
    }

    #[test]
    fn clear_removes_rows_and_shrinks_the_file() {
        let dir = scratch("clear");
        let path = dir.join("index.db");
        let mut store = Store::open(&path).unwrap();
        let wide = [11u8; 32];
        for i in 0..200 {
            store
                .put_prefix(
                    Path::new(&format!(r"C:\dir{i}\f{i}.jpg")),
                    i as u64 + 1,
                    None,
                    16_384,
                    wide,
                )
                .unwrap();
        }
        store.save().unwrap();
        let before = store.file_bytes();
        assert!(before > 0);
        store.clear().unwrap();
        assert_eq!(store.count().unwrap(), 0);
        assert!(store.get(Path::new(r"C:\dir1\f1.jpg")).unwrap().is_none());
        assert!(store.file_bytes() < before, "清空后文件也要瘦下来");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_binary_file_is_replaced_not_fatal() {
        let dir = scratch("legacy");
        let path = dir.join("index.bin");
        fs::write(&path, b"DUPIDX\0\0\x02\0\0\0garbage").unwrap();
        let mut store = Store::open(&path).unwrap();
        assert_eq!(store.count().unwrap(), 0);
        store
            .put_prefix(Path::new(r"C:\a.jpg"), 1, None, 16_384, [5u8; 32])
            .unwrap();
        store.save().unwrap();
        assert!(store.get(Path::new(r"C:\a.jpg")).unwrap().is_some());
        let _ = fs::remove_dir_all(&dir);
    }

    // ── 查询计划：覆盖索引 / 不用 LIKE ────────────────────────────────

    fn plan(db: &Path, sql: &str, binds: usize) -> String {
        let conn = RawConn::open(db).unwrap();
        let mut stmt = conn.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).unwrap();
        let blanks: Vec<&str> = vec![""; binds];
        let mut rows = stmt.query(rusqlite::params_from_iter(blanks)).unwrap();
        let mut out = String::new();
        while let Some(row) = rows.next().unwrap() {
            let detail: String = row.get(3).unwrap();
            out.push_str(&detail);
            out.push(' ');
        }
        out
    }

    #[test]
    fn selection_queries_use_covering_indexes_and_never_like() {
        let dir = scratch("plan");
        let path = dir.join("index.db");
        let mut store = Store::open(&path).unwrap();
        let hash = [6u8; 32];
        for i in 0..50 {
            let ext = if i % 2 == 0 { "jpg" } else { "png" };
            let size = i % 5; // 制造同尺寸桶
            store
                .put_prefix(
                    Path::new(&format!(r"C:\synth\a{}\f{i}.{ext}", i % 3)),
                    size,
                    None,
                    16_384,
                    hash,
                )
                .unwrap();
        }
        store.save().unwrap();
        drop(store);

        for (label, sql, binds) in [
            ("dup", SOLISHADOW_SIZES_SQL, 0usize),
            ("dir", DIR_SQL, 2),
            ("ext", EXT_SQL, 1),
        ] {
            let text = plan(&path, sql, binds);
            assert!(
                text.contains("COVERING INDEX"),
                "{label} 查询应当走覆盖索引，实际计划：{text}"
            );
            assert!(!sql.contains("LIKE"), "{label} 查询不许用 LIKE");
        }
        // 点查走 path 上的唯一索引（要取哈希列，所以不是覆盖索引）
        let text = plan(&path, GET_SQL, 1);
        assert!(text.contains("idx_path"), "点查应当走 idx_path，实际：{text}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn dir_prefix_is_a_range_scan() {
        let dir = scratch("range");
        let path = dir.join("index.db");
        let mut store = Store::open(&path).unwrap();
        let hash = [7u8; 32];
        for p in [
            r"C:\synth\a3\m17\f1.jpg",
            r"C:\synth\a3\m17\f2.jpg",
            r"C:\synth\a30\m17\f3.jpg",
            r"C:\synth\a3x\f4.jpg",
        ] {
            store.put_prefix(Path::new(p), 1, None, 16_384, hash).unwrap();
        }
        store.save().unwrap();
        // "a3" 不能误伤 "a30" / "a3x"：前缀带分隔符才是目录口径
        assert_eq!(store.count_under_dir(r"C:\synth\a3\").unwrap(), 2);
        assert_eq!(
            store.count_under_dir("c:/synth/a3/").unwrap(),
            2,
            "写法归一"
        );
        assert_eq!(store.count_under_dir(r"C:\synth").unwrap(), 4);
        assert_eq!(store.count_ext("jpg").unwrap(), 4);
        assert_eq!(store.count_ext(".JPG").unwrap(), 4, "扩展名等值也归一");
        let _ = fs::remove_dir_all(&dir);
    }
}
