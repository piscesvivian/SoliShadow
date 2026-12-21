//! 合成索引数据：与真实扫盘结果的字段一一对应。
//!
//! 生成过程是确定性的（固定种子 + 行号），所以 build / bench 两个进程
//! 各自生成的数据完全一致，不必再落一份"原始数据"文件。

use serde::{Deserialize, Serialize};

/// 文件元数据行。目录单独存一份，查询时不必每次从 path 里切。
#[derive(Clone, Serialize, Deserialize)]
pub struct Row {
    pub size: u64,
    pub path: String,
    pub dir: String,
    pub ext: String,
    pub mtime: i64,
    pub hash: [u8; 32],
}

pub const EXTS: &[&str] = &[
    "jpg", "png", "txt", "rs", "mp4", "dll", "pdf", "json", "log", "bin",
];
const EXT_WEIGHTS: &[u32] = &[30, 15, 15, 8, 8, 6, 5, 5, 4, 4];

/// 四档选择性的目录前缀：全部 / 1/16 / 1/256 / 1/16384。
/// 全部以 `/` 或目录尾结束，避免 "a3" 误伤 "a30"。
pub const PREFIXES: &[&str] = &[
    "C:/synth",
    "C:/synth/a3/",
    "C:/synth/a3/m17/",
    "C:/synth/a3/m17/l042/",
];

/// 前缀的区间上界：末字节 +1。`[p, upper)` 与 `starts_with(p)` 等价，
/// 这样前缀查询能走 B 树 / 有序数组的范围扫描，而不是 LIKE。
pub fn prefix_upper(p: &str) -> Option<String> {
    let mut b = p.as_bytes().to_vec();
    while let Some(last) = b.last_mut() {
        if *last < 0xFF {
            *last += 1;
            return String::from_utf8(b).ok();
        }
        b.pop();
    }
    None
}

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

pub fn rows(n: usize, seed: u64) -> Vec<Row> {
    let mut rng = Rng::new(seed);
    // 30% 的行从 5000 个"热门大小"里取，人为制造大量同尺寸组；
    // 其余落在 1 KiB–20 MB 的宽区间，碰撞很少。
    let hot: Vec<u64> = (0..5000)
        .map(|_| 4096 + rng.below(50_000_000))
        .collect();

    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let ext = EXTS[weighted(&mut rng)];
        let top = rng.below(16);
        let mid = rng.below(256);
        let leaf = rng.below(1024);
        let dir = format!("C:/synth/a{top}/m{mid:03}/l{leaf:04}");
        let path = format!("{dir}/f{i:07}.{ext}");

        let size = if rng.below(100) < 30 {
            hot[rng.below(hot.len() as u64) as usize]
        } else {
            1024 + rng.below(20_000_000)
        };
        let mtime = 1_600_000_000 + rng.below(200_000_000) as i64;

        let mut hash = [0u8; 32];
        for chunk in hash.chunks_mut(8) {
            chunk.copy_from_slice(&rng.next().to_le_bytes());
        }

        out.push(Row {
            size,
            path,
            dir,
            ext: ext.to_string(),
            mtime,
            hash,
        });
    }
    out
}

fn weighted(rng: &mut Rng) -> usize {
    let r = rng.below(100) as u32;
    let mut acc = 0;
    for (i, w) in EXT_WEIGHTS.iter().enumerate() {
        acc += *w;
        if r < acc {
            return i;
        }
    }
    EXTS.len() - 1
}
