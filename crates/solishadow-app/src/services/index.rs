//! 索引缓存：唯一碰索引文件的地方。
//!
//! 扫描线程收尾时的落盘在 `services::scan`（它拿着内核句柄），这里负责三件事：
//! 打开（顺带清理上一版的遗留文件）、读一次磁盘现状给缓存页、以及"清空"这种由界面按钮触发的动作。

use std::path::Path;

use crate::state::IndexStat;

/// 打开索引。会顺手删掉上一版留下的二进制索引 `index.bin`（格式已不兼容）。
pub fn open(path: &Path) -> solishadow_core::Index {
    let legacy = crate::state::legacy_index_path();
    if legacy != path && legacy.exists() {
        let _ = std::fs::remove_file(&legacy);
    }
    solishadow_core::Index::open(path.to_path_buf())
}

/// 读一次**磁盘上**的索引现状：条数与文件大小。
///
/// 启动时用它给缓存页垫底。以前这里只在扫描结束后才有值，于是"重启后打开缓存页"
/// 看到的是「已索引 0 / 命中率 —」，像是每次启动都把缓存清掉了。
pub fn stat(path: &Path) -> IndexStat {
    let mut st = IndexStat {
        path: path.to_path_buf(),
        ..Default::default()
    };
    // 没有索引文件就不要建一个空库出来（首次启动不该凭空多一个文件）。
    if !path.exists() {
        return st;
    }
    let mut idx = open(path);
    st.entries = idx.len() as u64;
    // 空库（刚清空 / 刚建出来）只剩表结构，几十 KB 的固定开销不该显示成「索引大小」。
    st.bytes = if st.entries > 0 {
        std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
    } else {
        0
    };
    st
}

/// 清空磁盘上的索引。下次扫描会重新算一遍。
pub fn clear(path: &Path) -> Result<(), String> {
    let mut idx = open(path);
    idx.clear().map_err(|e| e.to_string())
}
