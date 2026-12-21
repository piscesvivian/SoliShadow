//! 单行 kv：标签固定 72px 列、数值右对齐、行高 19px。
//!
//! `key` 既是翻译键也是默认 driver id（中文原文）；`measured` 变体额外给
//! 行 / 标签 / 数值挂 `<id>`、`<id>-l`、`<id>-v`，供验收脚本读取几何。

use gpui_kit::component::{h_flex, ActiveTheme as _};
use gpui_kit::prelude::*;
use gpui_kit as gpui;
use gpui_kit::*;

use crate::i18n::t as tr;

#[derive(gpui_kit::IntoElement)]
pub struct KvRow {
    key: &'static str,
    value: SharedString,
    id: Option<&'static str>,
    label_width: f32,
}

impl KvRow {
    pub fn new(key: &'static str, value: impl Into<SharedString>) -> Self {
        Self {
            key,
            value: value.into(),
            id: None,
            label_width: 72.,
        }
    }

    /// 给行 / 标签 / 数值挂稳定 id：`<id>` 是行，`<id>-l` 是标签列，`<id>-v` 是数值。
    pub fn measured(id: &'static str, key: &'static str, value: impl Into<SharedString>) -> Self {
        Self {
            id: Some(id),
            ..Self::new(key, value)
        }
    }
}

impl RenderOnce for KvRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let row_id: SharedString = match self.id {
            Some(id) => id.into(),
            None => self.key.into(),
        };
        let label_id: SharedString = match self.id {
            Some(id) => format!("{id}-l").into(),
            None => self.key.into(),
        };
        let value_id: SharedString = format!("{}-v", self.id.unwrap_or(self.key)).into();
        h_flex()
            .id(row_id)
            .test_support()
            .w_full()
            .min_w_0()
            .h(px(19.))
            .items_center()
            .gap_2()
            .child(
                div()
                    .id(label_id)
                    .test_support()
                    .w(px(self.label_width))
                    .flex_shrink_0()
                    .truncate()
                    .text_xs()
                    .line_height(relative(1.45))
                    .text_color(t.muted_foreground)
                    .child(tr(self.key)),
            )
            .child(
                div()
                    .id(value_id)
                    .test_support()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_align(gpui::TextAlign::Right)
                    .text_size(px(13.))
                    .line_height(relative(1.45))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.value),
            )
    }
}
