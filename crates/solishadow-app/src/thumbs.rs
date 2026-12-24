//! 缩略图管道。
//!
//! 为什么必须有这一层：
//! 一个 4000×3000 的 JPEG 解码后是 48 MB 纹素。列表里同时露 10 张就是 480 MB，
//! 100 万文件规模下"直接 `img(原图)`"必然把显存/内存打爆。
//!
//! 这里的做法：
//! 1. 统一缩到长边 320 px 的 JPEG，落在 `%LOCALAPPDATA%\solishadow\thumbs\`；
//! 2. 文件名是 `blake3(路径 + 大小 + mtime)`，内容变了自然换一份新的，不用失效逻辑；
//! 3. 生成放在后台线程池里做，UI 先显示占位块，做完再 `notify`——绝不阻塞渲染帧。
//!
//! 单张 320 px JPEG 约 10–20 KB，1 万张缩略图也就一两百 MB 磁盘，可以随时删。

use std::collections::HashSet;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

/// 缩略图长边。
pub const THUMB_EDGE: u32 = 320;

/// 缩略图缓存目录。
pub fn thumb_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("solishadow").join("thumbs")
}

/// 由 (路径, 大小, mtime) 派生的稳定文件名。
fn key(path: &Path, size: u64, mtime: Option<std::time::SystemTime>) -> String {
    let mut h = blake3::Hasher::new();
    h.update(path.to_string_lossy().as_bytes());
    h.update(&size.to_le_bytes());
    match mtime.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()) {
        Some(d) => {
            h.update(&d.as_secs().to_le_bytes());
            h.update(&d.subsec_nanos().to_le_bytes());
        }
        None => {
            h.update(b"none");
        }
    }
    h.finalize().to_hex().to_string()
}

/// 只读文件头拿原始宽高（不解码像素）。
///
/// 规则「像素更高」与预览用它：一张 4000×3000 的 JPEG 解码要几十毫秒，
/// 而尺寸在头部就有，几千张也只是一次次小读。
pub fn dimensions(path: &Path) -> Option<(u32, u32)> {
    let reader = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    reader.into_dimensions().ok()
}

/// 缩略图的落点（不保证已存在）。
pub fn thumb_path(path: &Path, size: u64, mtime: Option<std::time::SystemTime>) -> PathBuf {
    thumb_dir().join(format!("{}.jpg", key(path, size, mtime)))
}

/// 确保缩略图存在；返回可用路径。
///
/// 失败（解码不了、不是图片、磁盘写不了）时退回原图路径，让 GPUI 自己试试，
/// 这样至少不会因为一张坏图把整行变成空白。
pub fn ensure(path: &Path, size: u64, mtime: Option<std::time::SystemTime>) -> PathBuf {
    let out = thumb_path(path, size, mtime);
    if out.exists() {
        return out;
    }
    match generate(path, &out) {
        Ok(()) => out,
        Err(_) => path.to_path_buf(),
    }
}

fn generate(src: &Path, out: &Path) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let img = image::ImageReader::open(src)?.with_guessed_format()?.decode()?;
    let small = img.thumbnail(THUMB_EDGE, THUMB_EDGE);
    let rgb = small.to_rgb8();
    // 先写临时文件再改名：中途崩掉不会留下半张图。
    let tmp = out.with_extension("tmp");
    {
        let f = std::fs::File::create(&tmp)?;
        let mut w = BufWriter::new(f);
        let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut w, 80);
        enc.encode_image(&rgb)?;
        use std::io::Write;
        w.flush()?;
    }
    std::fs::rename(&tmp, out)?;
    Ok(())
}

/// 一轮渲染里请求过哪些缩略图，避免同一张图反复排后台任务。
#[derive(Default)]
pub struct Pending {
    set: HashSet<PathBuf>,
}

impl Pending {
    /// 已在队列里就返回 false。
    pub fn claim(&mut self, path: &Path) -> bool {
        self.set.insert(path.to_path_buf())
    }

    pub fn release(&mut self, path: &Path) {
        self.set.remove(path);
    }
}

/// 清掉整个缩略图目录（缓存页"清空缩略图"用）。
pub fn clear() -> std::io::Result<u64> {
    let dir = thumb_dir();
    let mut n = 0;
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            if std::fs::remove_file(e.path()).is_ok() {
                n += 1;
            }
        }
    }
    Ok(n)
}

/// 目录占用（字节）。
pub fn disk_usage() -> u64 {
    let dir = thumb_dir();
    let mut total = 0;
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            if let Ok(md) = e.metadata() {
                total += md.len();
            }
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_and_reuses_thumb() {
        let dir = std::env::temp_dir().join("solishadow-thumb-test");
        let _ = std::fs::create_dir_all(&dir);
        let src = dir.join("src.png");
        // 2000×1200 的纯色图，解码后是 9.6 MB 纹素——正是要避免直接塞进列表的体积。
        let img = image::RgbImage::from_pixel(2000, 1200, image::Rgb([20, 120, 200]));
        img.save(&src).unwrap();

        let out = ensure(&src, 12345, None);
        assert!(out.exists(), "缩略图应该被生成");
        assert_eq!(out.extension().unwrap(), "jpg");

        let t = image::open(&out).unwrap();
        assert!(t.width().max(t.height()) <= THUMB_EDGE);
        assert!(std::fs::metadata(&out).unwrap().len() < 100 * 1024);

        // 第二次命中文件，不再重算
        let again = ensure(&src, 12345, None);
        assert_eq!(again, out);

        // 分辨率只读文件头（不解码像素）：预览面板那一行要靠它，
        // 之前只查 `dims` 表、又只有规则④才批量填表，所以一直显示 "—"。
        assert_eq!(dimensions(&src), Some((2000, 1200)));
    }
}

