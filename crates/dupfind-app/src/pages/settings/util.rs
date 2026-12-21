//! 设置页的两个小件：11 px 说明行、以及带 240 上限的分段控件外壳。

use gpui_kit::component::h_flex;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::state::*;

/// 卡片底部的小字说明（原型 `faint` 行：11 px / 行高 1.55 / 上间距 8）。
pub(super) fn note_small(
    cx: &mut Context<AppState>,
    id: &'static str,
    text: SharedString,
) -> AnyElement {
    let t = tokens(cx);
    div()
        .id(id)
        .test_support()
        .mt_2()
        .text_size(px(11.))
        .line_height(relative(1.55))
        .text_color(t.muted_foreground)
        .child(text)
        .into_any_element()
}

/// 分段控件外壳：`flex:1` 但最宽 240（原型 `.pref-row .seg{flex:1;max-width:240px}`）。
/// 组件库的 `ToggleGroup` 不给轨道注册 test_support，所以外壳顺手把几何 id 补上。
pub(super) fn seg_slot(id: &'static str, seg: AnyElement) -> AnyElement {
    h_flex()
        .id(id)
        .test_support()
        .flex_1()
        .min_w_0()
        .max_w(px(240.))
        .child(seg)
        .into_any_element()
}
