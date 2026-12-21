//! postcard 方案：单文件 + 载入后建三份 u32 排序索引。
//!
//! 文件格式：`"IDXBENCH"` + u64 行数 + postcard 序列化的 `Vec<Row>`。
//! 载入时整文件读进内存 → 反序列化成连续的 `Vec<Row>` → 丢掉原始字节 →
//! 对行号数组按 size / dir / ext 各排一次序（每份 4 字节/行）。
//!
//! 三类查询都不扫全表：
//!   * 同尺寸 → 在 by_size 上按 size 连续段扫描，一段就是一组；
//!   * 目录前缀 → 在 by_dir 上二分下界，再顺序扫到不匹配为止；
//!   * 扩展名 → 在 by_ext 上二分出 [lower, upper) 区间，长度即命中数。

use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::Instant;

use crate::data::{EXTS, PREFIXES, Row};
use crate::mem::Sampler;
use crate::{AnyResult, Numbers, measure, ms};

const MAGIC: &[u8; 8] = b"IDXBENCH";

pub fn build(rows: &[Row], path: &Path) -> AnyResult<u64> {
    let payload = postcard::to_allocvec(rows)?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut w = BufWriter::new(File::create(path)?);
    w.write_all(MAGIC)?;
    w.write_all(&(rows.len() as u64).to_le_bytes())?;
    w.write_all(&payload)?;
    w.flush()?;
    drop(w);
    Ok(fs::metadata(path)?.len())
}

pub struct Store {
    rows: Vec<Row>,
    by_size: Vec<u32>,
    by_dir: Vec<u32>,
    by_ext: Vec<u32>,
}

pub fn bench(path: &Path, reps: usize, sampler: &Sampler) -> AnyResult<Numbers> {
    sampler.reset();
    let t = Instant::now();
    let (store, read_ms, sort_ms) = load(path)?;
    let cold_ms = ms(t);
    let load_peak = sampler.peak();
    sampler.reset();

    // 给报告用的分解：冷启动时间里"读盘+反序列化"和"建三份排序索引"各占多少。
    println!("postcard_phases read_deser_ms={read_ms:.1} index_build_ms={sort_ms:.1}");

    let rows = store.rows.len() as u64;
    let (dup_first, dup_ms, dup_count) = measure(reps, || dup_groups(&store));
    let (prefix_first, prefix_ms, prefix_count) = measure(reps, || prefix_hits(&store));
    let (ext_first, ext_ms, ext_count) = measure(reps, || ext_hits(&store));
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

fn load(path: &Path) -> AnyResult<(Store, f64, f64)> {
    let t_read = Instant::now();
    let bytes = fs::read(path)?;
    if bytes.len() < 16 || &bytes[..8] != MAGIC {
        return Err("postcard 索引文件头不合法".into());
    }
    let rows: Vec<Row> = postcard::from_bytes(&bytes[16..])?;
    drop(bytes);
    let read_ms = ms(t_read);

    let t_sort = Instant::now();
    let n = rows.len() as u32;
    let mut by_size: Vec<u32> = (0..n).collect();
    by_size.sort_unstable_by_key(|&i| rows[i as usize].size);
    let mut by_dir: Vec<u32> = (0..n).collect();
    by_dir.sort_unstable_by_key(|&i| rows[i as usize].dir.as_str());
    let mut by_ext: Vec<u32> = (0..n).collect();
    by_ext.sort_unstable_by_key(|&i| rows[i as usize].ext.as_str());
    let sort_ms = ms(t_sort);

    Ok((
        Store {
            rows,
            by_size,
            by_dir,
            by_ext,
        },
        read_ms,
        sort_ms,
    ))
}

fn dup_groups(store: &Store) -> u64 {
    let rows = &store.rows;
    let idx = &store.by_size;
    let mut groups = 0u64;
    let mut i = 0;
    while i < idx.len() {
        let size = rows[idx[i] as usize].size;
        let mut j = i + 1;
        while j < idx.len() && rows[idx[j] as usize].size == size {
            j += 1;
        }
        if j - i > 1 {
            groups += 1;
        }
        i = j;
    }
    groups
}

fn dir_prefix_count(store: &Store, prefix: &str) -> u64 {
    let rows = &store.rows;
    let idx = &store.by_dir;
    let start = idx.partition_point(|&i| rows[i as usize].dir.as_str() < prefix);
    let mut count = 0u64;
    for &i in &idx[start..] {
        if rows[i as usize].dir.starts_with(prefix) {
            count += 1;
        } else {
            break;
        }
    }
    count
}

fn prefix_hits(store: &Store) -> u64 {
    PREFIXES
        .iter()
        .map(|p| dir_prefix_count(store, p))
        .sum()
}

fn ext_count(store: &Store, ext: &str) -> u64 {
    let rows = &store.rows;
    let idx = &store.by_ext;
    let lo = idx.partition_point(|&i| rows[i as usize].ext.as_str() < ext);
    let hi = idx.partition_point(|&i| rows[i as usize].ext.as_str() <= ext);
    (hi - lo) as u64
}

fn ext_hits(store: &Store) -> u64 {
    EXTS.iter().map(|e| ext_count(store, e)).sum()
}
