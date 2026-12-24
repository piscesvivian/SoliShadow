//! 跨页面复用的小组件。每个文件只放一个组件，页面通过 `crate::components::X` 使用。

mod card;
mod drop_zone;
mod empty_state;
mod field_row;
mod file_card;
mod group_row;
mod kv_row;
mod location_row;
mod notice_bar;
mod page_shell;
mod progress_bar;
mod segmented;
mod skeleton;
mod status_tag;

pub use card::Card;
pub use drop_zone::DropZone;
pub use empty_state::EmptyState;
pub use field_row::FieldRow;
pub use file_card::{FileCard, FileMark};
pub use group_row::GroupRow;
pub use kv_row::KvRow;
pub use location_row::LocationRow;
pub use notice_bar::{NoticeBar, NoticeTone};
pub use page_shell::PageShell;
pub use progress_bar::ProgressBar;
pub use segmented::Segmented;
pub use skeleton::Skeleton;
pub use status_tag::{StatusTag, TagTone};
