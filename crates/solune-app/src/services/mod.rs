//! 与界面无关的后台动作：扫描任务、删除与还原、配置映射、索引缓存。
//!
//! 这一层只负责"干活"——起线程、走通道、调回收站、读写索引——不碰 GPUI。
//! 状态机（`state::Phase`）与界面留在 `state` / `pages`。

pub mod config;
pub mod delete;
pub mod index;
pub mod reveal;
pub mod scan;
pub mod verdict;
