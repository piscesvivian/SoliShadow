//! 域状态：一次扫描的输入、进度、结果与"保留/删除"判定。
//!
//! 判定层按设计文档 §5.2 必须可回退：所有改动都以 diff 形式进历史栈，
//! `Ctrl+Z` 逐条回退；执行之后历史栈冻结。
//!
//! 判定分两层，不能混：
//! - **规则链**（`RuleState`）产出"每组留哪一份"，开关一变就全库重算；
//! - **手动改判**（`overrides`）覆盖规则结果，可撤销、可一键恢复规则。
//!
//! 两件事分开记，才回答得了"我已经偏离规则多少处"。
//!
//! 文件按"一段状态 + 一组动作"切开，每份都不超过 300 行：
//! 模型（`model` / `rows`）、消息（`messages`）、状态与构造（`app` / `demo`）、
//! 扫描（`poll` / `scan` / `similar` / `phase`）、配置（`config`）、
//! 选择（`selection`）、判定（`judge` / `overrides`）、执行（`delete`）、
//! 展示侧工具（`view` / `util`）。

mod app;
mod config;
mod delete;
mod demo;
mod judge;
mod messages;
mod model;
mod overrides;
mod phase;
mod poll;
mod rows;
mod scan;
mod selection;
mod similar;
mod util;
mod view;

#[cfg(test)]
mod tests;

pub use app::AppState;
pub(crate) use judge::{best_index, deciding_rule};
pub use judge::dir_protected;
pub use messages::{AbortInfo, Change, Compare, CompareMode, IndexStat, Msg, ScanSnapshot, Step};
pub use model::{KeepRule, Page, ResultTab, RuleState, SortKey};
pub use phase::Phase;
pub use rows::{FEED_MAX, FeedFilter, FeedRow, FeedTally, FileRow, GroupRow, SimGroupRow};
pub use util::{default_index_path, human, human_duration, legacy_index_path, stage_index};
