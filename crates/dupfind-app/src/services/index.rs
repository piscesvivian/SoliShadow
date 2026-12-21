//! 索引缓存：唯一碰索引文件的地方。
//!
//! 扫描线程收尾时的落盘在 `services::scan`（它拿着内核句柄），
//! 这里只负责"清空"这种由界面按钮触发的动作。

use std::path::Path;

/// 清空磁盘上的索引。下次扫描会重新算一遍。
pub fn clear(path: &Path) -> Result<(), String> {
    let mut idx = dupfind_core::Index::open(path.to_path_buf());
    idx.clear().map_err(|e| e.to_string())
}
