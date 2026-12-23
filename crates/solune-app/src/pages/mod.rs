//! 页面：一页一个目录，`mod.rs` 只做汇总，`page.rs` 放视图，`state.rs` 放该页私有状态。
//!
//! 跨页复用的界面件在 `crate::components`，跨页共享的数据在 `crate::state`，
//! 与界面无关的后台动作在 `crate::services`。

pub(crate) mod cache;
pub(crate) mod compare;
pub(crate) mod progress;
pub(crate) mod results;
pub(crate) mod settings;
pub(crate) mod setup;
pub(crate) mod sim;
