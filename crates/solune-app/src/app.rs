//! 界面：导航壳 + 页头 + 浮层 + 底部执行条。
//!
//! 结构与原型一致：左侧 WinUI 式图标导航（186 px），右侧是页头 + 内容。
//! 页头定高 104 px，卡片从同一条基线开始 —— 切页不跳，见设计文档 §4。
//!
//! 按职责拆在 `app/` 下，这里只留公共出口与跨块常量：
//!
//! - [`shell`]：根布局（导航 + 页面 + 右键菜单 / 确认层）
//! - [`nav`]：左侧导航与页面路由
//! - [`page_head`]：页头（标题 / 副标题 / 配置摘要条）
//! - [`ctx_menu`]：右键菜单
//! - [`confirm`]：执行前 dry-run 确认层
//! - [`rules_bar`]：规则栏（规则芯片 + 保护区标签）
//! - [`action_bar`]：底部执行条
//! - [`titlebar`]：自绘标题栏（拖拽 / 双击最大化 / 三个窗口按钮）
//! - [`tokens`]：语义色快照与共享小件（meter / clickable / head_note）
//!
//! 纯业务动作（判定的账、路径样本）在 `services`，这里只管排版。

mod action_bar;
mod confirm;
pub(crate) mod design;
mod ctx_menu;
mod nav;
mod page_head;
mod rules_bar;
mod shell;
mod titlebar;
mod tokens;

/// 导航展开态宽度：对齐原型 `.rail.wide`（186）。
pub(crate) const NAV_W: f32 = 186.;

pub(crate) use crate::components::{
    Card, DropZone, EmptyState, FieldRow, FileCard, KvRow, LocationRow, NoticeBar, NoticeTone,
    PageShell, ProgressBar, Segmented, Skeleton, StatusTag, TagTone,
};
pub(crate) use tokens::{clickable, head_note, meter, text_w, tokens};
