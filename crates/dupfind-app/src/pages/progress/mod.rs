//! 扫描进度页：四段台账、文件流水、吞吐、产出与中止/继续入口。
//!
//! 页面预算（≤300 行/文件）把左右两栏拆到 `ledger` / `feed` / `side` / `foot`，
//! `page` 只留页头、顶部总进度与两栏顺序；本页私有状态在 `state`。

mod feed;
mod foot;
mod ledger;
mod page;
mod side;
mod state;

pub use state::ProgressState;
