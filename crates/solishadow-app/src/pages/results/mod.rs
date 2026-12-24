//! 重复结果页：工具条、组列表、组内卡片、三栏详情与预览。
//!
//! 页面预算（≤300 行/文件）倒逼出来的拆分：三栏与两条提示各占一个文件，
//! 纯格式化函数收在 `util`，`page` 只负责整体骨架与三栏宽度。
//! 本页私有状态（排序 / 页签 / 搜索框 / 展开位）在 `state`，不进 `AppState`。

mod detail;
mod list;
mod notices;
mod page;
mod preview;
mod state;
mod toolbar;
pub(crate) mod util;

pub use state::ResultsState;
