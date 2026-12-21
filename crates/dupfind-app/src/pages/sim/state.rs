//! 相似图页私有状态：结果集、进行中的进度与"跑过一轮没有"。

use crate::state::{FileRow, SimGroupRow};

#[derive(Default)]
pub struct SimState {
    /// 相似图分组（不属于重复结果，不参与删除）
    pub groups: Vec<SimGroupRow>,
    /// 枚举阶段收集到的全部图片，供手动重新比对
    pub images: Vec<FileRow>,
    /// 相似图线程是否在跑（与扫描独立，扫描结束后才启动）
    pub running: bool,
    /// 本轮扫描完成后是否还要接着跑相似图：决定 `Done` 之后 channel 是否保留
    pub pending: bool,
    pub done_n: u64,
    pub total: u64,
    pub scanned: u64,
    pub failed: u64,
    /// 是否跑完过一轮（空态文案要区分"没开"与"没找到"）
    pub ever_run: bool,
}
