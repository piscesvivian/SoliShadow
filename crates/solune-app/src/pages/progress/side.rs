//! 右栏：读取吞吐（按设备）、产出统计与异常事件。

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::i18n::t as tr;
use crate::i18n::tf;
use crate::state::*;

impl AppState {
    /// 每台设备一行（原型 `.dev-row`：上下 5 px、行间 1 px 分隔线），下面是 30 根采样柱。
    pub(super) fn progress_rate(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let shown = self.shown_rate();
        let mut card = Card::with_id("rate-head", "读取吞吐")
            .body_pad(4., 16., 8., 16.)
            .right(head_note(cx, format!("{}/s", human(shown as u64))));
        let mut rows = v_flex().w_full().min_w_0();
        for (ix, d) in self.devices.iter().enumerate() {
            rows = rows.child(
                h_flex()
                    .id(("dev-row", ix))
                    .test_support()
                    .w_full()
                    .min_w_0()
                    .gap_2()
                    .items_center()
                    .py(px(5.))
                    .when(ix > 0, |el| el.border_t_1().border_color(t.border))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(12.))
                            .line_height(relative(1.45))
                            .child(format!(
                                "{} · {}",
                                tr(d.media.label()),
                                d.root.to_string_lossy()
                            )),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(11.))
                            .line_height(relative(1.45))
                            .text_color(t.muted_foreground)
                            .child(tf("队列 {}", &[&d.concurrency])),
                    ),
            );
        }
        if self.devices.is_empty() {
            rows = rows.child(
                h_flex().w_full().py(px(5.)).items_center().child(
                    div()
                        .flex_1()
                        .text_size(px(12.))
                        .line_height(relative(1.45))
                        .child(tr("还没有开始读盘")),
                ),
            );
        }
        let max = self.rate_history.iter().cloned().fold(1f32, f32::max);
        let spark = h_flex()
            .id("rate-spark")
            .test_support()
            .w_full()
            .h(px(30.))
            .mt_2()
            .gap(px(2.))
            .items_end()
            .children(self.rate_history.iter().map(|v| {
                div()
                    .flex_1()
                    .min_h(px(1.))
                    .h(px((v / max * 30.).clamp(1., 30.)))
                    .rounded(px(1.))
                    .bg(t.primary)
                    .opacity(0.5)
            }));
        card = card.child(
            v_flex().w_full().min_w_0().child(rows).child(spark).child(
                div()
                    .id("rate-note")
                    .test_support()
                    .text_size(px(11.))
                    .line_height(relative(1.45))
                    .mt_1()
                    .text_color(t.muted_foreground)
                    .child(tr("慢盘队列压到 1 并单独排序，不让它抢 NVMe 的带宽")),
            ),
        );
        div()
            .id("rate-card")
            .test_support()
            .w_full()
            .child(card)
            .into_any_element()
    }
}

impl AppState {
    /// 产出：2×2 统计格（原型 `.stat3`），格内标签 11 px、数值 15 px。
    pub(super) fn progress_output(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let est_free: u64 = self.groups.iter().map(|g| g.wasted()).sum();
        // 流式扫描期间两组数字分开看：还没定案的候选组是"可能"，定案了才是"确认"。
        let confirmed = self.groups.iter().filter(|g| !g.provisional).count();
        let pending = self.groups.len() - confirmed;
        let cell = |k: &'static str, v: String| {
            v_flex()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_size(px(11.))
                        .line_height(relative(1.45))
                        .text_color(t.muted_foreground)
                        .child(tr(k)),
                )
                .child(
                    div()
                        .text_size(px(15.))
                        .line_height(relative(1.45))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(v),
                )
        };
        let card = Card::with_id("output-head", "产出").child(
            v_flex()
                .w_full()
                .min_w_0()
                .gap_2()
                .child(
                    h_flex()
                        .w_full()
                        .gap_4()
                        .child(cell("进入比对的候选", self.stats.candidates.to_string()))
                        .child(cell("已确认重复组", confirmed.to_string())),
                )
                .child(
                    h_flex()
                        .w_full()
                        .gap_4()
                        .child(cell("候选组（待校验）", pending.to_string()))
                        .child(cell("预计可释放", human(est_free))),
                )
                .child(
                    h_flex()
                        .w_full()
                        .gap_4()
                        .child(cell(
                            "索引命中（免读盘）",
                            self.stats.cache_hits.to_string(),
                        ))
                        .child(cell(
                            "已读",
                            human(
                                self.scan_read_bytes()
                                    .max(self.stats.prefix_bytes + self.stats.full_bytes),
                            ),
                        )),
                ),
        );
        div()
            .id("output-card")
            .test_support()
            .w_full()
            .child(card)
            .into_any_element()
    }
}

impl AppState {
    /// 事件：只记异常与决策，最多 132 px 高（原型 `.log`）。
    pub(super) fn progress_events(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let mut events = v_flex().w_full().min_w_0().mt_1().gap(px(5.));
        let recent: Vec<_> = self.errors.iter().rev().take(8).collect();
        if recent.is_empty() {
            events = events.child(
                div()
                    .text_size(px(11.))
                    .line_height(relative(1.45))
                    .text_color(t.muted_foreground)
                    .child(tr("暂无异常")),
            );
        }
        for row in recent {
            events = events.child(
                h_flex().w_full().min_w_0().gap_3().child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(11.))
                        .line_height(relative(1.45))
                        .text_color(t.warn)
                        .child(tf(
                            "读取失败 · {}",
                            &[&row.path.to_string_lossy()],
                        )),
                ),
            );
        }
        let events_hint = head_note(cx, tr("只记异常与决策"));
        let card = Card::with_id("events-head", "事件")
            .body_pad(4., 16., 12., 16.)
            .right(events_hint)
            .child(
                events
                    .id("event-log")
                    .test_support()
                    .max_h(px(132.))
                    .overflow_y_scroll(),
            );
        div()
            .id("events-card")
            .test_support()
            .w_full()
            .child(card)
            .into_any_element()
    }
}
