//! 空态：一句标题 + 一句解释（+ 可选动作）。
//!
//! 结果页、相似图页的"没有数据"是同一副骨架：垂直居中、标题 13/14 px、
//! 说明 11/12 px 灰字、间距 8。这里只把结构收口，文案仍由页面给 —— 同一句
//! "暂无数据"在不同语境下含义相反，不能进组件。

use gpui_kit::component::{v_flex, ActiveTheme as _};
use gpui_kit::prelude::*;
use gpui_kit::*;

#[derive(gpui_kit::IntoElement)]
pub struct EmptyState {
    title: SharedString,
    hint: SharedString,
    title_size: f32,
    hint_width: Option<f32>,
    children: Vec<AnyElement>,
}

impl EmptyState {
    pub fn new(title: impl Into<SharedString>, hint: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            hint: hint.into(),
            title_size: 13.,
            hint_width: None,
            children: Vec::new(),
        }
    }

    pub fn title_size(mut self, size: f32) -> Self {
        self.title_size = size;
        self
    }

    /// 说明文字的最大宽度（超了换行并居中）；不设就单行。
    pub fn hint_width(mut self, width: f32) -> Self {
        self.hint_width = Some(width);
        self
    }

    /// 标题下方的动作（「开始比对」「去扫描设置」这类出口）。
    pub fn child(mut self, el: impl IntoElement) -> Self {
        self.children.push(el.into_any_element());
        self
    }
}

impl RenderOnce for EmptyState {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let mut hint = div()
            .text_xs()
            .text_color(t.muted_foreground)
            .child(self.hint);
        if let Some(width) = self.hint_width {
            hint = hint.max_w(px(width)).text_center();
        }
        let content = vec![
            div()
                .text_size(px(self.title_size))
                .child(self.title)
                .into_any_element(),
            hint.into_any_element(),
        ]
        .into_iter()
        .chain(self.children)
        .collect::<Vec<_>>();
        v_flex()
            .flex_1()
            .min_h_0()
            .items_center()
            .justify_center()
            .gap_2()
            .children(content)
    }
}
