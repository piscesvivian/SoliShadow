//! 相似图管道：解码 → 9×8 灰度 → dHash → 聚类。
//!
//! 设计文档 §8.8：精确重复之后再做感知重复。解码依赖留在应用层，
//! 指纹与聚类算法在 `solishadow_core::similar`（可单测、CLI 也能用）。
//!
//! 为什么在应用层解码：`image` 是一个不小的依赖，内核保持"只读字节、不认格式"；
//! 相似图本来就是桌面端的展示能力。

use std::path::Path;
use std::time::Duration;

use solishadow_core::similar;

use crate::state::{FileRow, SimGroupRow};

/// dHash 的采样网格：宽 9 得 8 个横向比较，高 8 得 64 位。
const GRID_W: u32 = 9;
const GRID_H: u32 = 8;

/// 解码一张图并算出 (dHash, 原始宽高)。
///
/// 缩放用 Triangle：dHash 只比相邻像素强弱，双线性足够，且比 Lanczos 快一个量级。
pub fn hash_image(path: &Path) -> Result<(u64, (u32, u32)), String> {
    let img = image::ImageReader::open(path)
        .map_err(|e| e.to_string())?
        .with_guessed_format()
        .map_err(|e| e.to_string())?
        .decode()
        .map_err(|e| e.to_string())?;
    let dims = (img.width(), img.height());
    let luma = img.to_luma8();
    let small = image::imageops::resize(
        &luma,
        GRID_W,
        GRID_H,
        image::imageops::FilterType::Triangle,
    );
    let grid: Vec<u8> = small.pixels().map(|p| p.0[0]).collect();
    Ok((similar::dhash(&grid), dims))
}

/// 一次相似图比对的结果。
pub struct SimilarRun {
    pub groups: Vec<SimGroupRow>,
    pub scanned: u64,
    pub failed: u64,
}

/// 对一批图片做相似聚类。
///
/// `images` 会被按大小从大到小排序：高分辨率那份先当领队，组内展示顺序自然
/// 是"最可能该保留的在前面"。`tick` 每 8 张回调一次，用于进度条。
pub fn run(
    images: &mut Vec<FileRow>,
    max_dist: u32,
    mut tick: impl FnMut(u64, u64),
    stop: &dyn Fn() -> bool,
    paused: &dyn Fn() -> bool,
) -> SimilarRun {
    images.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.path.cmp(&b.path)));
    let total = images.len() as u64;
    let mut hashes: Vec<u64> = Vec::with_capacity(images.len());
    // hashes 里第 k 项对应的图片下标
    let mut owner: Vec<usize> = Vec::with_capacity(images.len());
    let mut dims: Vec<Option<(u32, u32)>> = Vec::with_capacity(images.len());
    let mut scanned = 0u64;
    let mut failed = 0u64;

    for (ix, row) in images.iter().enumerate() {
        if stop() {
            break;
        }
        // 暂停在图片粒度上生效：已经算完的指纹不丢，继续时接着走。
        while paused() && !stop() {
            std::thread::sleep(Duration::from_millis(30));
        }
        if stop() {
            break;
        }
        scanned += 1;
        match hash_image(&row.path) {
            Ok((h, d)) => {
                hashes.push(h);
                owner.push(ix);
                dims.push(Some(d));
            }
            Err(_) => failed += 1,
        }
        if scanned % 8 == 0 || ix as u64 + 1 == total {
            tick(scanned, total);
        }
    }

    let clusters = similar::cluster(&hashes, max_dist);
    let mut groups: Vec<SimGroupRow> = clusters
        .into_iter()
        .map(|c| {
            // 领队按"像素更多"选（设计文档 §4 的规则④）：dHash 只认指纹，
            // 分辨率更高的那份才该当参照。尺寸都读不出来时退回输入顺序（文件更大者在前）。
            let mut all: Vec<(usize, u32)> = vec![(c.leader, 0)];
            all.extend(c.members);
            let score = |k: usize| {
                dims[k]
                    .map(|(w, h)| w as u64 * h as u64)
                    .unwrap_or(0)
            };
            // 平手时保留原领队（输入顺序更靠前 = 文件更大），不要因为遍历顺序反复换人。
            let mut lead = c.leader;
            for (k, _) in &all {
                if score(*k) > score(lead) {
                    lead = *k;
                }
            }
            all.sort_by_key(|(k, _)| *k);
            let mut files = Vec::with_capacity(all.len());
            let mut dists = Vec::with_capacity(all.len());
            let mut px = Vec::with_capacity(all.len());
            files.push(images[owner[lead]].clone());
            dists.push(0);
            px.push(dims[lead]);
            for (k, _) in all.into_iter().filter(|(k, _)| *k != lead) {
                files.push(images[owner[k]].clone());
                dists.push(similar::hamming(hashes[lead], hashes[k]));
                px.push(dims[k]);
            }
            SimGroupRow {
                files,
                dists,
                dims: px,
            }
        })
        .collect();
    // 张数多的先看：相似组越大，越值得先处理。
    groups.sort_by(|a, b| {
        b.files
            .len()
            .cmp(&a.files.len())
            .then_with(|| b.files[0].size.cmp(&a.files[0].size))
            .then_with(|| a.files[0].path.cmp(&b.files[0].path))
    });

    SimilarRun {
        groups,
        scanned,
        failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn row(path: PathBuf) -> FileRow {
        let size = std::fs::metadata(&path).unwrap().len();
        FileRow::from_path(path, size)
    }

    /// 把 9×8 的目标灰度放大成一张 90×80 的 PNG，让解码链路真的走一遍。
    fn write_grid(dir: &Path, name: &str, grid: &[u8]) -> PathBuf {
        let p = dir.join(name);
        let img = image::RgbImage::from_fn(90, 80, |x, y| {
            let gx = (x * 9 / 90) as usize;
            let gy = (y * 8 / 80) as usize;
            let v = grid[gy * 9 + gx];
            image::Rgb([v, v, v])
        });
        img.save(&p).unwrap();
        p
    }

    fn gradient() -> Vec<u8> {
        let mut g = vec![0u8; 72];
        for y in 0..8 {
            for x in 0..9 {
                g[y * 9 + x] = (x * 20) as u8;
            }
        }
        g
    }

    #[test]
    fn decodes_and_clusters_near_images() {
        let dir = std::env::temp_dir().join("solishadow-similar-app-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let a = gradient();
        let mut b = a.clone();
        // 只翻转第一行第 4/5 两个像素的关系 ⇒ dHash 差 1 位。
        b[4] = 200;
        b[5] = 0;
        // 反相 + 反向：dHash 全反，距离 64。
        let c: Vec<u8> = (0..72).map(|i| 255 - a[i]).collect();

        let ra = row(write_grid(&dir, "a.png", &a));
        let rb = row(write_grid(&dir, "b.png", &b));
        let rc = row(write_grid(&dir, "c.png", &c));

        let mut images = vec![ra, rb, rc];
        let run = run(&mut images, similar::MAX_DISTANCE, |_, _| {}, &|| false, &|| false);
        assert_eq!(run.failed, 0);
        assert_eq!(run.groups.len(), 1, "只有 a/b 相似，c 应该单独");
        let g = &run.groups[0];
        assert_eq!(g.files.len(), 2);
        assert_eq!(g.dists, vec![0, 1]);
        assert_eq!(g.similarity(1), 98);

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn stops_early_when_cancelled() {
        let dir = std::env::temp_dir().join("solishadow-similar-stop-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = write_grid(&dir, "a.png", &gradient());
        let mut images = vec![row(p)];
        let run = run(&mut images, similar::MAX_DISTANCE, |_, _| {}, &|| true, &|| false);
        assert_eq!(run.scanned, 0);
        assert!(run.groups.is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }
}
