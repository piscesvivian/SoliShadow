//! 缓存页的两种重复小件：卡片底部说明（`.est-note`）与读盘对比条（`.bar-cmp .row`）。

use gpui_kit as gpui;
use gpui_kit::component::h_flex;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::i18n::t as tr;
use crate::state::*;

/// 卡片底部的一句说明：上边一条分隔线（原型 `.est-note`：上间距 4、内上 12）。
pub(super) fn note_block(
    cx: &mut Context<AppState>,
    id: &'static str,
    text: SharedString,
) -> AnyElement {
    let t = tokens(cx);
    div()
        .id(id)
        .test_support()
        .mt_1()
        .pt_3()
        .border_t_1()
        .border_color(t.border)
        .text_size(px(12.))
        .line_height(relative(1.6))
        .text_color(t.muted_foreground)
        .child(text)
        .into_any_element()
}

/// 读盘对比的一行：标签 76 + 轨道 8 高 + 数值 92 右对齐（原型 `.bar-cmp .row`）。
pub(super) fn bar_row(
    cx: &mut Context<AppState>,
    id: &'static str,
    label: &'static str,
    pct: f32,
    value: String,
    color: Hsla,
) -> AnyElement {
    let t = tokens(cx);
    h_flex()
        .id(id)
        .test_support()
        .w_full()
        .min_w_0()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .id(format!("{id}-lab"))
                .test_support()
                .w(px(76.))
                .flex_shrink_0()
                .text_size(px(12.))
                .line_height(relative(1.45))
                .text_color(t.muted_foreground)
                .child(tr(label)),
        )
        .child(
            div()
                .id(format!("{id}-track"))
                .test_support()
                .flex_1()
                .min_w_0()
                .h(px(8.))
                .rounded(px(4.))
                .bg(t.muted)
                .overflow_hidden()
                .child(
                    div()
                        .h_full()
                        .w(relative(pct.clamp(0., 1.)))
                        .rounded(px(4.))
                        .bg(color),
                ),
        )
        .child(
            div()
                .id(format!("{id}-val"))
                .test_support()
                .w(px(92.))
                .flex_shrink_0()
                .text_align(gpui::TextAlign::Right)
                .text_size(px(12.))
                .line_height(relative(1.45))
                .child(value),
        )
        .into_any_element()
}
