//! 相似图片页：感知重复的展示，不参与"每组留一份"的删除判定。
//!
//! 与「重复图片」页刻意分开：相似图字节不同，不做"每组留一份"，也不进删除队列。
//! 预算（≤300 行/文件）把三栏拆到 `list` / `detail`，`page` 只留骨架与进度条。

mod detail;
mod list;
mod page;
mod state;

pub use state::SimState;
