//! 标题栏左上角那枚小标。
//!
//! 图标只有一份真源：`assets/brand-icon.png`（256 px，由 `tools\make-icon.ps1`
//! 从彩色草书「影」裁出）。GPUI 的 `img()` 只认路径不认内存字节，所以第一次用到时
//! 把嵌入的 PNG 落到 `%LOCALAPPDATA%\solishadow\brand-icon.png`，之后每帧都读同一个路径，
//! 命中 GPUI 的资源缓存；换了图标重新编译，字节长度变了会自动覆盖。
use std::path::PathBuf;
use std::sync::OnceLock;

const PNG: &[u8] = include_bytes!("../assets/brand-icon.png");

/// 标题栏小标的路径（首次调用时落盘）。
pub fn icon_path() -> PathBuf {
    static PATH: OnceLock<PathBuf> = OnceLock::new();
    PATH.get_or_init(|| {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let dir = base.join("solishadow");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("brand-icon.png");
        let stale = match std::fs::metadata(&path) {
            Ok(m) => m.len() != PNG.len() as u64,
            Err(_) => true,
        };
        if stale {
            let _ = std::fs::write(&path, PNG);
        }
        path
    })
    .clone()
}
