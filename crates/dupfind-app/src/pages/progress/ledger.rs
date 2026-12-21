//! 左栏上半：四段台账（每段独立计时、独立进度条）。
//!
//! 行结构照原型 `.stg`：序号圆点 + 名称 + 方法标签 + 计数 + 细节 + 3 px 条。
//! 计算口径（原型值）：行高 = 8+8 内边距 + 20 首行 + 8 间距 + 16 细行 + 8 间距 + 3 = 71。

use gpui_kit::component::progress::Progress;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::i18n::t as tr;
use crate::state::*;
use dupfind_core::Stage;
impl AppState {
    pub(super) fn progress_ledger(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let stage_ix = self.stage.map(stage_index);
        // (方法标签, 这一段的说明)：与原型 `.stg-tag` / `.stg-sub` 一一对应。
        let meta = [
            ("MFT", "FSCTL_ENUM_USN_DATA · 直读文件表，不走目录遍历"),
            ("64 KB", "单次顺序读 · 已知格式跳过可变长头部"),
            ("BLAKE3", "从前缀处续算到文件尾，不重读 · 按物理位置排序"),
            ("抽检", "只对即将删除的文件逐字节复核（可选档）"),
        ];
        let ledger_hint = head_note(cx, tr("每段独立计时，慢盘上不做「一根条走到底」"));
        let mut rows = v_flex().w_full().gap_0p5();
        for (ix, stage) in [
            Stage::Enumerate,
            Stage::Prefix,
            Stage::Full,
            Stage::Verify,
        ]
        .iter()
        .enumerate()
        {
            let on = stage_ix == Some(ix);
            let done = matches!(stage_ix, Some(cur) if cur > ix) || (stage_ix.is_none() && self.ever_scanned);
            let (idx_fg, idx_border, idx_bg) = if done {
                (t.primary_fg, t.success, t.success)
            } else if on {
                (t.primary, t.primary, t.background)
            } else {
                (t.muted_foreground, t.border_strong, t.background)
            };
            let frac = self.stage_fraction(ix);
            let counts = if self.stage_total[ix] > 0 {
                format!(
                    "{:.0}% · {} / {} 个文件",
                    frac * 100.,
                    self.stage_done[ix],
                    self.stage_total[ix]
                )
            } else if self.stage_done[ix] > 0 {
                format!("{} 个文件", self.stage_done[ix])
            } else {
                "—".to_string()
            };
            let detail = if on && !self.stage_detail.is_empty() {
                self.stage_detail.clone()
            } else {
                meta[ix].1.to_string()
            };
            rows = rows.child(
                v_flex()
                    .id(("stage-row", ix))
                    .test_support()
                    .w_full()
                    .min_w_0()
                    .gap_2()
                    .p_2()
                    .rounded(px(6.))
                    .when(on, |el| el.bg(t.muted))
                    .child(
                        h_flex()
                            .w_full()
                            .min_w_0()
                            .gap_2()
                            .items_center()
                            .child(
                                div()
                                    .size(px(20.))
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded_full()
                                    .border_1()
                                    .border_color(idx_border)
                                    .bg(idx_bg)
                                    .text_size(px(10.))
                                    .text_color(idx_fg)
                                    .child(format!("{}", ix + 1)),
                            )
                            .child(
                                h_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_2()
                                    .items_center()
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .text_size(px(13.))
                                            .line_height(relative(1.45))
                                            .when(on, |el| el.font_weight(FontWeight::SEMIBOLD))
                                            .child(tr(stage.label())),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .h(px(18.))
                                            .px(px(6.))
                                            .flex()
                                            .items_center()
                                            .rounded(px(99.))
                                            .border_1()
                                            .border_color(t.border_strong)
                                            .text_size(px(11.))
                                            .text_color(t.muted_foreground)
                                            .child(meta[ix].0),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(px(12.))
                                    .line_height(relative(1.45))
                                    .text_color(t.muted_foreground)
                                    .child(counts),
                            ),
                    )
                    .child(
                        div()
                            .id(("stage-sub", ix))
                            .test_support()
                            .min_w_0()
                            .truncate()
                            .text_size(px(11.))
                            .line_height(relative(1.45))
                            .text_color(t.muted_foreground)
                            .child(detail),
                    )
                    .child(meter(
                        ("stage-bar", ix),
                        Progress::new(("stage-progress", ix))
                            .value(frac * 100.)
                            .h(px(3.)),
                    )),
            );
        }
        let card = Card::with_id("stage-head", "阶段")
            .body_pad(4., 16., 8., 16.)
            .right(ledger_hint)
            .child(rows);
        div()
            .id("stage-card")
            .test_support()
            .w_full()
            .child(card)
            .into_any_element()
    }
}
