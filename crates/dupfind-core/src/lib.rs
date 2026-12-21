//! 查重内核：枚举 → 前缀 → 全量 → 逐字节，外加"谁是原件"的名字排序。
//!
//! 这一层不知道 UI 的存在，也不知道"删除"这个词。它只回答：
//! **哪些文件的字节是同一份，以及删到只剩一个能省多少。**

pub mod device;
pub mod enumerate;
pub mod hash;
pub mod index;
pub mod ladder;
pub mod model;
pub mod naming;
pub mod similar;
pub mod volume;

pub use device::{Media, Plan, RootPlan};
pub use enumerate::EnumMethod;
pub use hash::{PREFIX_LEN, files_equal, full_hash, prefix_hash, prefix_hash_len};
pub use index::{Index, SharedIndex};
pub use ladder::scan;
pub use model::{
    Confirm, DeviceStat, DupGroup, FileEntry, FileKind, ProgressSink, ScanConfig, ScanReport,
    ScanStats, Silent, Stage, is_image_path,
};
