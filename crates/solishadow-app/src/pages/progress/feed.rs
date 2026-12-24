//! 左栏下半：最近 100 个文件的流水（新文件在上），按状态筛选。
//!
//! 行结构照原型 `.feed-row`：7 px 状态点 + 路径 + 体积，行高 = 3+3 内边距 + 16 = 22。

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::i18n::t as tr;
use crate::i18n::tf;
use crate::state::*;
use solishadow_core::FileKind;
impl AppState {
    pub(super) fn progress_feed(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let sel = FeedFilter::ALL
            .iter()
            .position(|f| *f == self.progress.feed_filter)
            .unwrap_or(0);
        let this = cx.entity();
        let items = FeedFilter::ALL
            .iter()
            .enumerate()
            .map(|(ix, f)| {
                (
                    ElementId::Name(format!("feed-{ix}").into()),
                    SharedString::from(tr(f.label())),
                )
            })
            .collect();
        let filter = Segmented::new("feed-filter", items, sel)
            .height(20.)
            .on_select(move |ix, _w, cx| {
                let f = FeedFilter::ALL[ix.min(FeedFilter::ALL.len() - 1)];
                this.update(cx, |s, cx| {
                    s.progress.feed_filter = f;
                    cx.notify();
                });
            });

        let mut feed = v_flex()
            .id("feed")
            .test_support()
            .w_full()
            .h(px(236.))
            .px_2()
            .pb_2()
            .overflow_y_scroll();
        let mut shown = 0usize;
        // `feed` 是 push_back 追加，反向遍历即新文件在上；窗口淘汰不影响累计计数，
        // 计数单独记在 `feed_counts` 里。
        for (ix, row) in self.feed.iter().rev().enumerate() {
            if !self.progress.feed_filter.matches(row.kind) {
                continue;
            }
            let (label, dot, strong) = match row.kind {
                FileKind::Candidate => ("候选", t.primary, true),
                FileKind::Unique | FileKind::SkippedSmall => ("跳过", t.warn, false),
                FileKind::Error => ("异常", t.danger, false),
            };
            feed = feed.child(
                h_flex()
                    .id(("feed-row", ix))
                    .test_support()
                    .aria_label(format!(
                        "{} {} {}",
                        tr(label),
                        human(row.row.size),
                        row.row.path.to_string_lossy()
                    ))
                    .w_full()
                    .min_w_0()
                    .gap_2()
                    .px(px(4.))
                    .py(px(3.))
                    .items_center()
                    .rounded(px(4.))
                    .hover(|el| el.bg(t.muted))
                    .child(
                        div()
                            .w(px(14.))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .child(div().size(px(7.)).rounded_full().bg(dot)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(11.))
                            .line_height(relative(1.45))
                            .text_color(if strong {
                                t.foreground
                            } else {
                                t.muted_foreground
                            })
                            .child(row.row.path.to_string_lossy().to_string()),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(11.))
                            .line_height(relative(1.45))
                            .text_color(t.muted_foreground)
                            .child(human(row.row.size)),
                    ),
            );
            shown += 1;
            if shown >= FEED_WINDOW {
                break;
            }
        }
        if shown == 0 {
            // 空态要区分“还没开扫”和“这一类确实没有记录”：
            // 扫描了几千个文件后「异常」页签仍写“还没有开扫”，会让人以为
            // 异常根本没被采集。数据里没有这一类，就明确说这一类为空。
            let msg = if self.scanning && self.stats.files_seen == 0 {
                "等待第一个文件…"
            } else if !self.scanning && self.stats.files_seen == 0 {
                "还没有开扫"
            } else if self.progress.feed_filter == FeedFilter::Error {
                "本次扫描没有读取失败"
            } else {
                "这一类暂时没有记录"
            };
            feed = feed.child(
                div()
                    .text_size(px(11.))
                    .line_height(relative(1.45))
                    .text_color(t.muted_foreground)
                    .child(tr(msg)),
            );
        }
        // 三个计数并排，口径必须一致：候选取内核的精确总数（枚举 / 前缀阶段的分母），
        // 跳过与异常本来就逐条上报。候选**行**在哈希阶段仍是每 64 个取样一条，
        // 免得百万文件把通道灌满——但计数不能跟着采样走，否则会显示成几千而不是几万。
        let cand_n = self.stats.candidates;
        let skip_n = self.feed_counts.skipped;
        let feed_hint = head_note(cx, tr("最近处理的 100 个文件"));
        let card = Card::with_id("feed-card-head", "文件流水")
            .body_pad(0., 0., 0., 0.)
            .right(feed_hint)
            .child(
                v_flex()
                    .w_full()
                    .min_w_0()
                    .child(
                        h_flex()
                            .id("feed-head")
                            .test_support()
                            .w_full()
                            .min_w_0()
                            .gap_2()
                            .items_center()
                            .px_2()
                            .pb_1()
                            .child(filter)
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(px(11.))
                                    .line_height(relative(1.45))
                                    .text_color(t.muted_foreground)
                                    .child(tf(
                                        "候选 {} · 跳过 {} · 异常 {}",
                                        &[&cand_n, &skip_n, &self.feed_counts.error],
                                    )),
                            ),
                    )
                    .child(feed),
            );
        div()
            .id("feed-card")
            .test_support()
            .w_full()
            .child(card)
            .into_any_element()
    }
}
