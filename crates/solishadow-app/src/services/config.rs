//! 扫描配置与介质计划：把界面上的选项翻译成内核参数，不含任何界面状态。
//!
//! 放在服务层是为了让"这一轮怎么扫"只有一个出口：过期判定（三条影响结果集的
//! 选项）与真正开扫用的是同一份数据，不会出现界面说采样、内核跑全量。

use std::path::Path;

use solishadow_core::{Confirm, RootPlan, ScanConfig};

/// 一次扫描的可调项。只影响快慢的（索引 / NTFS 直读）也在这里，标注清楚。
#[derive(Clone, Copy)]
pub struct ScanOptions {
    pub min_size: u64,
    pub confirm: Confirm,
    /// 采样窗口（字节）。0 表示按介质自动。
    pub prefix_len: usize,
    pub images_only: bool,
    /// 相似图要用枚举阶段的全部图片清单
    pub collect_images: bool,
    /// 只影响快慢：拿不到卷句柄会自动回退
    pub use_mft: bool,
    /// 只影响快慢：索引文件不存在就冷扫
    pub use_index: bool,
}

impl ScanOptions {
    /// 翻成内核配置。索引只在开着时才挂上去。
    pub fn to_config(&self, index_path: &Path) -> ScanConfig {
        ScanConfig {
            min_size: self.min_size,
            confirm: self.confirm,
            prefix_len: self.prefix_len,
            follow_links: false,
            images_only: self.images_only,
            collect_images: self.collect_images,
            use_mft: self.use_mft,
            cache: if self.use_index {
                // 走 services::index::open：顺手清掉上一版的二进制索引文件。
                Some(std::sync::Arc::new(std::sync::Mutex::new(
                    crate::services::index::open(index_path),
                )))
            } else {
                None
            },
        }
    }
}

/// 位置列表的介质计划（每块盘一次存储 IOCTL，调用方自己按 roots 缓存结果）。
pub fn media_plans(roots: &[std::path::PathBuf]) -> Vec<RootPlan> {
    solishadow_core::device::plan(roots).roots
}
