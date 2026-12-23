//! 状态标签：可带小圆点、可选底色，尺寸由调用点给（各处的行高不同）。

use gpui_kit::component::{h_flex, ActiveTheme as _};
use gpui_kit::prelude::*;
use gpui_kit::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TagTone {
    Neutral,
    Primary,
    Success,
    Danger,
}

#[derive(gpui_kit::IntoElement)]
pub struct StatusTag {
    label: SharedString,
    tone: TagTone,
    /// `None` = 用主题 `muted`；`Some(None)` = 无底色；`Some(Some(c))` = 指定色。
    bg: Option<Option<Hsla>>,
    pad_x: f32,
    pad_y: f32,
    radius: f32,
    font: f32,
    height: Option<f32>,
}

impl StatusTag {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            tone: TagTone::Neutral,
            bg: None,
            pad_x: 8.,
            pad_y: 2.,
            radius: 3.,
            font: 12.,
            height: None,
        }
    }

    pub fn tone(mut self, tone: TagTone) -> Self {
        self.tone = tone;
        self
    }

    /// 指定底色；不调用时按 `muted` 填充，传 `None` 则无底色。
    pub fn bg(mut self, bg: Option<Hsla>) -> Self {
        self.bg = Some(bg);
        self
    }

    pub fn pad(mut self, x: f32, y: f32) -> Self {
        self.pad_x = x;
        self.pad_y = y;
        self
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    pub fn font(mut self, font: f32) -> Self {
        self.font = font;
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }
}

impl RenderOnce for StatusTag {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let color = match self.tone {
            TagTone::Neutral => t.muted_foreground,
            TagTone::Primary => t.primary,
            TagTone::Success => t.success,
            TagTone::Danger => t.danger,
        };
        let mut tag = h_flex()
            .flex_shrink_0()
            .items_center()
            .px(px(self.pad_x))
            .py(px(self.pad_y))
            .rounded(px(self.radius))
            .text_size(px(self.font))
            .text_color(color);
        let bg = self.bg.unwrap_or(Some(t.muted));
        if let Some(bg) = bg {
            tag = tag.bg(bg);
        }
        if let Some(height) = self.height {
            tag = tag.h(px(height));
        }
        tag.child(self.label)
    }
}
