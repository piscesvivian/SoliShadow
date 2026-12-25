//! 进度页私有状态：文件流水的筛选口径与滚动位置。

use gpui_kit::*;

use crate::state::FeedFilter;

pub struct ProgressState {
    pub feed_filter: FeedFilter,
    /// 流水（虚拟列表）的行高表：行高固定 22 px，只在行数变化时重建。
    pub feed_rows: std::rc::Rc<Vec<Size<Pixels>>>,
    /// 流水的滚动句柄必须跨帧保存：`v_virtual_list` 每帧新建句柄，
    /// 不接回旧句柄的话滚轮位移下一帧就归零，表现为"列表滚不动"。
    pub feed_scroll: gpui_kit::base::VirtualListScrollHandle,
    /// 是否跟随末行。贴底时跟随（新文件自动滚进视野），往上翻看历史时放手。
    pub feed_follow: bool,
    /// 有没有"该贴底了"这件事还没做（新行进来 / 换页签 / 重新开扫）。
    ///
    /// 只在有新内容时才贴底，而不是每帧都贴：每帧都贴的话滚轮刚把视口拉起来，
    /// 下一帧就会被拽回末行，用户根本翻不动。
    pub feed_pin: bool,
}

impl Default for ProgressState {
    fn default() -> Self {
        Self {
            feed_filter: FeedFilter::All,
            feed_rows: std::rc::Rc::new(Vec::new()),
            feed_scroll: gpui_kit::base::VirtualListScrollHandle::new(),
            feed_follow: true,
            feed_pin: true,
        }
    }
}

