//! 页头：标题 22 + 副标题 13 + 可选的配置摘要条（cfg-note 12 px）。
//!
//! 定高 104 px：两张页面的卡片必须从同一条基线开始，否则切页会跳（见设计文档 §4）。

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::tokens::tokens;
use crate::i18n::t as tr;
use crate::state::AppState;

/// 页头内容块的最小高度（外框另有上内边距 12，见 [`AppState::page_head`]）。
pub(super) const PAGE_HEAD: f32 = 104.;

impl AppState {
    pub(crate) fn page_head(&self, cx: &mut Context<Self>, chip: Option<String>) -> AnyElement {
        let t = tokens(cx);
        // 照原型 `.page-head`：外框上内边距 12（原 32 减去标题栏高度）、左右 24，
        // 内容块最小高 104、顶对齐。
        // 标题 22 与副标题 13 紧邻（间距 4），第三行是配置摘要小条（cfg-note：12 px、
        // 灰底、内边距 3/9、与副标题间距 8）。卡片从同一条基线开始，切页不跳。
        let mut inner = v_flex()
            .w_full()
            .min_w_0()
            .min_h(px(PAGE_HEAD))
            .gap_0()
            .child(
                div()
                    .text_size(px(22.))
                    .line_height(relative(1.45))
                    .font_weight(FontWeight::SEMIBOLD)
                    .id("page-title")
                    .aria_label(tr(self.page.title()))
                    .test_support()
                    .child(tr(self.page.title())),
            )
            .child(
                div()
                    .id("page-sub")
                    .test_support()
                    .mt_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(13.))
                    .line_height(relative(1.45))
                    .text_color(t.muted_foreground)
                    .child(tr(self.page.hint())),
            );
        if let Some(chip) = chip {
            inner = inner.child(
                h_flex().w_full().min_w_0().mt_2().child(
                    h_flex()
                        .id("cfg-note")
                        .test_support()
                        .items_center()
                        .gap(px(6.))
                        .px(px(9.))
                        .py(px(3.))
                        .rounded(px(4.))
                        .bg(t.muted)
                        .text_size(px(12.))
                        .line_height(relative(1.45))
                        .text_color(t.muted_foreground)
                        .child(chip),
                ),
            );
        }
        v_flex()
            .id("page-head")
            .test_support()
            .w_full()
            .min_w_0()
            .flex_shrink_0()
            // 自绘标题栏占 36 px，页头保留 12 px 上内边距（原型 32 px 里减掉
            // 标题栏吃掉的呼吸空间），两者相加不会叠成双倍空白。
            .pt(px(12.))
            .px_6()
            .child(inner)
            .into_any_element()
    }
}
