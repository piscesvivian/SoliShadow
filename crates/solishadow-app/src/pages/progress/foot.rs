//! 底部汇总条：已读 / 吞吐 / 剩余 / 按设置排除 / 失败，右侧一句保存说明。
//!
//! 「按设置排除」不叫「跳过」：跳过去像"扫描跳过了这些文件"或"比对跳过了"，
//! 实际含义是这些文件被设置挡在候选集之外（低于最小文件、或开了只比对图片），
//! 从来没进过比对 —— 所以它们也不会出现在文件流水里。
//!
//! 原型 `.scan-foot`：贴在滚动内容末尾（sticky 只在滚动到最底时才可见），
//! 12/16 内边距、1 px 描边、10 px 圆角、上间距 16。

use gpui_kit::component::h_flex;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::i18n::t as tr;
use crate::state::*;
impl AppState {
    pub(super) fn progress_foot(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let shown_rate = self.shown_rate();
        let read = self.scan_read_bytes().max(
            self.stats.prefix_bytes + self.stats.full_bytes,
        );
        let eta = if !self.scanning {
            "—".to_string()
        } else {
            self.eta()
                .map(human_duration)
                .unwrap_or_else(|| tr("估算中").to_string())
        };
        let pair = |id: &'static str, k: &'static str, v: String| {
            h_flex()
                .id(id)
                .test_support()
                .flex_shrink_0()
                .gap_1()
                .items_center()
                .child(div().child(tr(k)))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.foreground)
                        .child(v),
                )
        };
        h_flex()
            .id("scan-foot")
            .test_support()
            .w_full()
            .min_w_0()
            .mt_4()
            .px_4()
            .py_3()
            .gap_4()
            .items_center()
            .rounded(px(10.))
            .border_1()
            .border_color(t.border)
            .bg(t.elevated)
            .text_size(px(12.))
            .line_height(relative(1.45))
            .text_color(t.muted_foreground)
            .child(pair("foot-read", "已读", human(read)))
            .child(pair(
                "foot-rate",
                if self.scanning { "瞬时" } else { "平均" },
                format!("{}/s", human(shown_rate as u64)),
            ))
            .child(pair("foot-eta", "剩余", eta))
            .child(pair(
                "foot-skip",
                "按设置排除",
                (self.stats.skipped_small + self.stats.skipped_nonimage).to_string(),
            ))
            .child(pair("foot-fail", "读取失败", self.stats.read_errors.to_string()))
            .child(div().flex_1())
            .child(
                div()
                    .flex_shrink_0()
                    .text_size(px(11.))
                    .text_color(t.muted_foreground)
                    .child(tr("进度已保存，可中断后续扫")),
            )
            .into_any_element()
    }
}
