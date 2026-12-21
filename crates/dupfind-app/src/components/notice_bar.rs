//! 通栏提示条：一行标题 + 可选副标题 + 右侧动作（+ 可选附加行）。
//!
//! 结果页的「配置已改」「已中止」都是这套结构：贴着内容顶部的通栏、灰底、
//! 底边框、左侧 13 px 强调符。颜色只按语气取主题色，页面不再自己挑 hex。

use gpui_kit::component::{h_flex, v_flex, ActiveTheme as _};
use gpui_kit::prelude::*;
use gpui_kit::*;

/// 提示条语气：只决定强调色（图标 / 标题 / 左边框）。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NoticeTone {
    Warn,
    Neutral,
}

#[derive(gpui_kit::IntoElement)]
pub struct NoticeBar {
    id: &'static str,
    tone: NoticeTone,
    icon: Option<SharedString>,
    title: SharedString,
    sub: Option<SharedString>,
    actions: Vec<AnyElement>,
    rows: Vec<AnyElement>,
}

impl NoticeBar {
    pub fn new(id: &'static str, title: impl Into<SharedString>) -> Self {
        Self {
            id,
            tone: NoticeTone::Warn,
            icon: None,
            title: title.into(),
            sub: None,
            actions: Vec::new(),
            rows: Vec::new(),
        }
    }

    pub fn tone(mut self, tone: NoticeTone) -> Self {
        self.tone = tone;
        self
    }

    /// 标题左边的强调符（原型用 `!`，也有页面用图标）。不给就不占位。
    pub fn icon(mut self, icon: impl Into<SharedString>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn sub(mut self, sub: impl Into<SharedString>) -> Self {
        self.sub = Some(sub.into());
        self
    }

    /// 右侧动作，按顺序排在标题行末尾。
    pub fn action(mut self, el: impl IntoElement) -> Self {
        self.actions.push(el.into_any_element());
        self
    }

    /// 标题行下方的附加行（明细 / 闸门清单）。
    pub fn row(mut self, el: impl IntoElement) -> Self {
        self.rows.push(el.into_any_element());
        self
    }
}

impl RenderOnce for NoticeBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let accent = match self.tone {
            NoticeTone::Warn => t.warning,
            NoticeTone::Neutral => t.border,
        };
        let mut head = h_flex().gap_3().items_center();
        if let Some(icon) = self.icon {
            head = head.child(
                div()
                    .flex_shrink_0()
                    .text_size(px(13.))
                    .text_color(accent)
                    .child(icon),
            );
        }
        let mut texts = v_flex().flex_1().min_w_0().gap_0p5().child(
            div()
                .text_size(px(13.))
                .text_color(t.foreground)
                .child(self.title),
        );
        if let Some(sub) = self.sub {
            texts = texts.child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child(sub),
            );
        }
        head = head.child(texts).children(self.actions);

        v_flex()
            .id(self.id)
            .test_support()
            .w_full()
            .flex_shrink_0()
            .px_4()
            .py_2()
            .gap_1()
            .border_b_1()
            .border_color(accent)
            .bg(t.muted)
            .child(head)
            .children(self.rows)
    }
}
