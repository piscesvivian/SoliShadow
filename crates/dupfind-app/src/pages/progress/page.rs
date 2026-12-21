//! 扫描进度页骨架：页头、顶部总进度、左右两栏与底部汇总条。
//!
//! 布局照原型 `#view-scan`：整页可滚、面板最宽 1120 居中、左右 1fr / 360，
//! 两栏间距 16、栏内卡片间距 16。

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::{Disableable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::i18n::t as tr;
use crate::state::*;

impl AppState {
    pub(crate) fn render_progress(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let cols = h_flex()
            .id("scan-cols")
            .test_support()
            .mt_4()
            .w_full()
            .min_w_0()
            .gap_4()
            .items_start()
            .child(
                v_flex()
                    .id("scan-main")
                    .test_support()
                    .flex_1()
                    .min_w_0()
                    .gap_3()
                    .child(self.progress_ledger(cx))
                    .child(self.progress_feed(cx)),
            )
            .child(
                v_flex()
                    .id("scan-side")
                    .test_support()
                    .w(px(360.))
                    .flex_shrink_0()
                    .gap_3()
                    .child(self.progress_rate(cx))
                    .child(self.progress_output(cx))
                    .child(self.progress_events(cx)),
            );

        let panel = v_flex()
            .id("scan-panel")
            .test_support()
            .w_full()
            .max_w(px(1120.))
            .mx_auto()
            .child(self.progress_top(cx))
            .child(self.progress_total(cx))
            .child(cols)
            .child(self.progress_foot(cx));

        // 滚动条是覆盖式的（不占布局宽度），与原型里把滚动条宽度抹成 0 同构。
        let body = v_flex()
            .id("scan-wrap")
            .test_support()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .p_6()
            .child(panel);

        PageShell::body(div(), "progress-body", body)
            .page_bg()
            .into_any_element()
    }

    /// 页头：标题 + 一行位置摘要，右侧是暂停 / 边扫边看 / 停止。
    fn progress_top(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let title = if self.paused {
            "已暂停"
        } else if self.scanning {
            "正在扫描"
        } else {
            "扫描进度"
        };
        let places: Vec<String> = self
            .roots
            .iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect();
        let sub = if places.is_empty() {
            "还没有选择扫描位置".to_string()
        } else {
            format!(
                "{} — {} 个文件 · {} 个位置",
                places.join(" · "),
                self.stats.files_seen,
                places.len()
            )
        };

        h_flex()
            .id("scan-top")
            .test_support()
            .w_full()
            .min_w_0()
            .items_start()
            .justify_between()
            .gap_6()
            .child(
                v_flex()
                    .min_w_0()
                    .gap_1()
                    .child(
                        div()
                            .id("scan-title")
                            .test_support()
                            .text_size(px(22.))
                            .line_height(relative(1.45))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr(title)),
                    )
                    .child(
                        div()
                            .id("scan-sub")
                            .test_support()
                            .min_w_0()
                            .truncate()
                            .text_size(px(13.))
                            .line_height(relative(1.45))
                            .text_color(t.muted_foreground)
                            .child(sub),
                    ),
            )
            .child(
                h_flex()
                    .id("scan-actions")
                    .test_support()
                    .flex_shrink_0()
                    .gap_2()
                    .pt_1()
                    .child(clickable(
                        "scan-pause",
                        Button::new("pause-scan")
                            .label(if self.paused { tr("继续") } else { tr("暂停") })
                            .disabled(!self.scanning)
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_pause(cx))),
                    ))
                    .child(clickable(
                        "scan-peek",
                        Button::new("peek-results")
                            .label(tr("边扫边看结果"))
                            .ghost()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.page = Page::Results;
                                cx.notify();
                            })),
                    ))
                    .child(clickable(
                        "scan-stop",
                        Button::new("stop-scan")
                            .label(if self.stopping {
                                tr("正在停止…")
                            } else {
                                tr("停止并查看已有结果")
                            })
                            .ghost()
                            .disabled(!self.scanning)
                            .on_click(cx.listener(|this, _, _, cx| this.stop_scan(cx))),
                    )),
            )
            .into_any_element()
    }

    /// 顶部总进度：6 px 通栏条 + 一行「百分比 / 已用 / 剩余 / 确认级别」。
    fn progress_total(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let pct = self.scan_percent();
        let elapsed = self
            .elapsed()
            .map(human_duration)
            .unwrap_or_else(|| "0 秒".to_string());
        let remain = if !self.scanning {
            "—".to_string()
        } else {
            self.eta()
                .map(human_duration)
                .unwrap_or_else(|| "估算中".to_string())
        };

        v_flex()
            .id("scan-total")
            .test_support()
            .mt_3()
            .gap_2()
            .child(meter(
                "scan-total-bar",
                Progress::new("scan-progress")
                    .value(pct * 100.)
                    .h(px(6.)),
            ))
            .child(
                h_flex()
                    .id("scan-total-line")
                    .test_support()
                    .w_full()
                    .min_w_0()
                    .gap_3()
                    .items_baseline()
                    .child(
                        div()
                            .id("scan-pct")
                            .test_support()
                            .flex_shrink_0()
                            .text_size(px(22.))
                            .line_height(relative(1.45))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("{:.0}%", pct * 100.)),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(12.))
                            .line_height(relative(1.45))
                            .text_color(t.muted_foreground)
                            .child(format!("已用 {elapsed} · 剩余 {remain}")),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(12.))
                            .line_height(relative(1.45))
                            .text_color(t.muted_foreground)
                            .child(format!("确认级别：{}", tr(self.confirm.label()))),
                    ),
            )
            .into_any_element()
    }

    /// 扫描中报瞬时吞吐，结束后改报"总读取 / 总用时"的平均值。
    pub(super) fn shown_rate(&self) -> f64 {
        let total_read = self
            .scan_read_bytes()
            .max(self.stats.prefix_bytes + self.stats.full_bytes);
        if self.scanning {
            self.rate_bps
        } else {
            match self.elapsed() {
                Some(d) if d.as_secs_f64() > 0. => total_read as f64 / d.as_secs_f64(),
                _ => self.rate_bps,
            }
        }
    }
}
