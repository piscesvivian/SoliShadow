//! rusqlite（bundled）方案：单表 + 三个二级索引。
//!
//! 建库：一个事务灌 100 万行，再统一 CREATE INDEX（比逐行维护索引快得多），
//! 最后 ANALYZE。构建期关日志，成品只读打开。
//!
//! 查询全部走索引，不使用 LIKE，更没有 `%ext` 这种前后通配：
//!   * 同尺寸：GROUP BY size HAVING COUNT(*)>1，覆盖索引 idx_size；
//!   * 目录前缀：dir >= ? AND dir < ?（前缀上界=末字节+1），覆盖索引 idx_dir；
//!   * 扩展名：ext = ?（等值），覆盖索引 idx_ext。

use std::fs;
use std::path::Path;
use std::time::Instant;

use rusqlite::{Connection, OpenFlags, Statement, params};

use crate::data::{EXTS, PREFIXES, Row, prefix_upper};
use crate::mem::Sampler;
use crate::{AnyResult, Numbers, measure, ms};

pub const DUP_SQL: &str =
    "SELECT COUNT(*) FROM (SELECT size FROM files GROUP BY size HAVING COUNT(*) > 1)";
pub const PREFIX_SQL: &str = "SELECT COUNT(*) FROM files WHERE dir >= ?1 AND dir < ?2";
pub const EXT_SQL: &str = "SELECT COUNT(*) FROM files WHERE ext = ?1";

pub fn build(rows: &[Row], path: &Path) -> AnyResult<u64> {
    if path.exists() {
        fs::remove_file(path)?;
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }

    let mut conn = Connection::open(path)?;
    conn.execute_batch(
        "PRAGMA journal_mode=OFF;
         PRAGMA synchronous=OFF;
         PRAGMA temp_store=MEMORY;
         CREATE TABLE files(
             id    INTEGER PRIMARY KEY,
             size  INTEGER NOT NULL,
             path  TEXT    NOT NULL,
             dir   TEXT    NOT NULL,
             ext   TEXT    NOT NULL,
             mtime INTEGER NOT NULL,
             hash  BLOB    NOT NULL
         );",
    )?;

    {
        let tx = conn.transaction()?;
        {
            let mut ins = tx.prepare(
                "INSERT INTO files(size, path, dir, ext, mtime, hash)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for r in rows {
                ins.execute(params![
                    r.size as i64,
                    r.path.as_str(),
                    r.dir.as_str(),
                    r.ext.as_str(),
                    r.mtime,
                    &r.hash[..]
                ])?;
            }
        }
        tx.commit()?;
    }

    conn.execute_batch(
        "CREATE INDEX idx_size ON files(size);
         CREATE INDEX idx_dir  ON files(dir);
         CREATE INDEX idx_ext  ON files(ext);
         ANALYZE;",
    )?;

    print_plans(&conn)?;
    drop(conn);
    Ok(fs::metadata(path)?.len())
}

fn print_plans(conn: &Connection) -> AnyResult<()> {
    for (label, sql) in [
        ("dup   ", DUP_SQL),
        ("prefix", PREFIX_SQL),
        ("ext   ", EXT_SQL),
    ] {
        let mut stmt = conn.prepare(&format!("EXPLAIN QUERY PLAN {sql}"))?;
        // EXPLAIN 也要满足占位符个数，绑定空串即可（只编译，不执行）。
        let blanks = vec![""; stmt.parameter_count()];
        let mut rows = stmt.query(rusqlite::params_from_iter(blanks))?;
        while let Some(row) = rows.next()? {
            let detail: String = row.get(3)?;
            println!("plan {label} | {detail}");
        }
    }
    Ok(())
}

pub fn bench(path: &Path, reps: usize, sampler: &Sampler) -> AnyResult<Numbers> {
    sampler.reset();
    let t = Instant::now();

    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut dup_stmt = conn.prepare(DUP_SQL)?;
    let mut prefix_stmts: Vec<(String, String, Statement)> = Vec::new();
    for p in PREFIXES {
        let upper = prefix_upper(p).ok_or("无法计算前缀上界")?;
        prefix_stmts.push((p.to_string(), upper, conn.prepare(PREFIX_SQL)?));
    }
    let mut ext_stmts: Vec<(&'static str, Statement)> = Vec::new();
    for e in EXTS {
        ext_stmts.push((e, conn.prepare(EXT_SQL)?));
    }
    let rows: u64 = conn.query_row("SELECT max(id) FROM files", [], |r| {
        r.get::<_, Option<i64>>(0)
    })?
    .unwrap_or(0) as u64;

    let cold_ms = ms(t);
    let load_peak = sampler.peak();
    sampler.reset();

    let (dup_first, dup_ms, dup_count) = measure(reps, || {
        dup_stmt
            .query_row([], |r| r.get::<_, i64>(0))
            .expect("dup 查询失败") as u64
    });

    let (prefix_first, prefix_ms, prefix_count) = measure(reps, || {
        let mut total = 0u64;
        for (prefix, upper, stmt) in prefix_stmts.iter_mut() {
            total += stmt
                .query_row(params![&*prefix, &*upper], |r| r.get::<_, i64>(0))
                .expect("前缀查询失败") as u64;
        }
        total
    });

    let (ext_first, ext_ms, ext_count) = measure(reps, || {
        let mut total = 0u64;
        for (ext, stmt) in ext_stmts.iter_mut() {
            total += stmt
                .query_row(params![*ext], |r| r.get::<_, i64>(0))
                .expect("扩展名查询失败") as u64;
        }
        total
    });

    let query_peak = sampler.peak();

    Ok(Numbers {
        rows,
        cold_ms,
        load_peak,
        query_peak,
        dup_first_ms: dup_first,
        dup_ms,
        dup_count,
        prefix_first_ms: prefix_first,
        prefix_ms,
        prefix_count,
        ext_first_ms: ext_first,
        ext_ms,
        ext_count,
    })
}
