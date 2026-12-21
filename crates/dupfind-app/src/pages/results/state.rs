//! 结果页私有状态：排序口径、页签、搜索框与几处只在结果页存在的开关。

use gpui_kit::component::input::InputState;
use gpui_kit::*;

use crate::state::{ResultTab, SortKey};

pub struct ResultsState {
    /// 排序口径（只改显示顺序，不动判定）
    pub sort: SortKey,
    /// 页签：重复图片 / 重复文件 / 相似图片
    pub tab: ResultTab,
    /// 搜索关键词（来自搜索框）
    pub filter: String,
    /// 组内超过 12 个副本时，是否展开看全部
    pub show_all_files: bool,
    /// 结果页的搜索框（首次渲染结果页时创建）
    pub search: Option<Entity<InputState>>,
    /// 搜索框是否持有焦点：有焦点时 J/K/X 要让位给输入
    pub search_focused: bool,
    /// 组列表（虚拟列表）的尺寸表：行高固定，按可见组数缓存
    pub rows_size: std::rc::Rc<Vec<gpui::Size<gpui::Pixels>>>,
    /// 诊断条里"为什么是空的"闸门清单是否展开
    pub show_gates: bool,
}

impl Default for ResultsState {
    fn default() -> Self {
        Self {
            sort: SortKey::Wasted,
            tab: ResultTab::Images,
            filter: String::new(),
            show_all_files: false,
            search: None,
            search_focused: false,
            rows_size: std::rc::Rc::new(Vec::new()),
            show_gates: false,
        }
    }
}
