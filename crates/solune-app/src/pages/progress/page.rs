//! 扫描进度页骨架：页头、顶部总进度、左右两栏与底部汇总条。
//!
//! 骨架与其余页同一条：内容区吃满窗口（不再有 1120 上限居中），
//! 左右 24 / 上 16 / 下 24 内边距、栏间距 24、右栏 320、整块纵向滚动。
//! 原型 `#view-scan` 的 1120 定宽与 1fr/360 定栏是"固定布局"的来源：
//! 宽屏右侧留白、窄屏左栏被挤到 110 px 开始切字，这里改成随内容区自适应。
//! 窄到左栏不足 [`SCAN_MIN_MAIN`] 时右栏落到左栏下面，宁可长一屏也不切内容。

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::{Disableable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::i18n::t as tr;
use crate::i18n::tf;
use crate::state::*;

/// 右栏宽度：与扫描设置 / 缓存 / 设置同一套骨架（`PageShell` 的默认 side 宽）。
const SCAN_SIDE_W: f32 = 320.;
/// 左栏最小可用宽度：再窄就改成单栏，否则阶段台账与流水表头会互相挤到切字。
const SCAN_MIN_MAIN: f32 = 400.;

impl AppState {
    pub(crate) fn render_progress(&mut self, cx: &mut Context<Self>) -> AnyElement {
        // 内容区可用宽度 = 窗口宽 - 导航；两栏之外还有 24+24 内边距与 24 栏间距。
        let content_w = self.frame.0 - NAV_W;
        let stacked = content_w - 48. - 24. - SCAN_SIDE_W < SCAN_MIN_MAIN;

        let mut main = v_flex()
            .id("scan-main")
            .test_support()
            .flex_1()
            .min_w_0()
            .gap_3()
            .child(self.progress_ledger(cx))
            .child(self.progress_feed(cx));
        let mut side = v_flex()
            .id("scan-side")
            .test_support()
            .min_w_0()
            .gap_3()
            .child(self.progress_rate(cx))
            .child(self.progress_output(cx))
            .child(self.progress_events(cx));
        side = if stacked {
            side.w_full()
        } else {
            side.w(px(SCAN_SIDE_W)).flex_shrink_0()
        };
        if stacked {
            main = main.w_full();
        }

        let cols = if stacked {
            v_flex()
                .id("scan-cols")
                .test_support()
                .mt_4()
                .w_full()
                .min_w_0()
                .gap_6()
                .child(main)
                .child(side)
        } else {
            h_flex()
                .id("scan-cols")
                .test_support()
                .mt_4()
                .w_full()
                .min_w_0()
                .gap_6()
                .items_start()
                .child(main)
                .child(side)
        };

        let panel = v_flex()
            .id("scan-panel")
            .test_support()
            .w_full()
            .min_w_0()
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
            .min_w_0()
            .overflow_y_scroll()
            .px_6()
            .pt_4()
            .pb_6()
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
            tr("还没有选择扫描位置").to_string()
        } else {
            let groups = if self.groups.is_empty() {
                String::new()
            } else {
                // 流式扫描：组是一边扫一边冒出来的，页头直接告诉用户"现在就能点进去看"。
                format!(
                    " · {}",
                    tf("已出 {} 组", &[&self.groups.len()])
                )
            };
            format!(
                "{} — {}{}",
                places.join(" · "),
                tf(
                    "{} 个文件 · {} 个位置",
                    &[&self.stats.files_seen, &places.len()]
                ),
                groups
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
                            .label(if self.paused {
                                tr("继续")
                            } else {
                                tr("暂停")
                            })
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
            .unwrap_or_else(|| tf("{} 秒", &[&0]));
        let remain = if !self.scanning {
            "—".to_string()
        } else {
            self.eta()
                .map(human_duration)
                .unwrap_or_else(|| tr("估算中").to_string())
        };

        v_flex()
            .id("scan-total")
            .test_support()
            .mt_3()
            .gap_2()
            .child(meter(
                "scan-total-bar",
                Progress::new("scan-progress").value(pct * 100.).h(px(6.)),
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
                            .child(tf("已用 {} · 剩余 {}", &[&elapsed, &remain])),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(12.))
                            .line_height(relative(1.45))
                            .text_color(t.muted_foreground)
                            .child(tf(
                                "确认级别：{}",
                                &[&tr(self.confirm.label()).to_string()],
                            )),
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
