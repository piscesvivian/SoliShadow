//! 进度条薄封装：轨道 + 填充，只负责比例与配色。
//!
//! 组件库里没有"只有一根条"的进度语义（`Progress` 带标签与百分比排版），
//! 而 dock / 相似图比对需要的是 3–4 px 的纯条，所以这里只包一层 div，
//! 颜色仍取主题 token，不自己写 hex。

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::*;

#[derive(gpui_kit::IntoElement)]
pub struct ProgressBar {
    value: f32,
    width: Option<f32>,
    height: f32,
    track: Option<Hsla>,
    fill: Option<Hsla>,
}

impl ProgressBar {
    /// `value` 是 0–1 的比例，超出自动夹回。
    pub fn new(value: f32) -> Self {
        Self {
            value,
            width: None,
            height: 4.,
            track: None,
            fill: None,
        }
    }

    /// 定宽条（dock 的 160 px）。不设就撑满父级。
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    pub fn fill(mut self, fill: Hsla) -> Self {
        self.fill = Some(fill);
        self
    }

    pub fn track(mut self, track: Hsla) -> Self {
        self.track = Some(track);
        self
    }
}

impl RenderOnce for ProgressBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let pct = self.value.clamp(0., 1.);
        let track = self.track.unwrap_or(t.muted);
        let fill = self.fill.unwrap_or(t.primary);
        let mut fill_el = div().h_full().rounded_full().bg(fill);
        fill_el = match self.width {
            Some(w) => fill_el.w(px(w * pct)),
            None => fill_el.w(relative(pct)),
        };
        let mut el = div()
            .h(px(self.height))
            .flex_shrink_0()
            .rounded_full()
            .bg(track)
            .overflow_hidden();
        el = match self.width {
            Some(w) => el.w(px(w)),
            None => el.w_full(),
        };
        el.child(fill_el)
    }
}
