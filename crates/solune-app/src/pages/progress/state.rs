//! 进度页私有状态：文件流水的筛选口径。

use crate::state::FeedFilter;

pub struct ProgressState {
    pub feed_filter: FeedFilter,
}

impl Default for ProgressState {
    fn default() -> Self {
        Self {
            feed_filter: FeedFilter::All,
        }
    }
}
