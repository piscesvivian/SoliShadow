//! 左栏下半：文件流水。扫过的每个文件都在这一条清单里（视口跟随最后一行）。
//!
//! 行结构照原型 `.feed-row`：7 px 状态点 + 路径 + 体积，行高 = 3+3 内边距 + 16 = 22。
//!
//! 三件事必须一起成立，否则这条流水会被读错：
//! 1. **页签口径互不兼职**：候选 = 可能重复，唯一 = 同尺寸只有它一个，
//!    跳过 = 不在扫描范围内（后缀 / 大小过滤），错误 = 读失败。以前"跳过"同时
//!    装了唯一文件和被过滤的文件，底部那条又只算被过滤的，两个数并排就是自相矛盾。
//! 2. **旧行在上、新行在下**，滚动到底就自动跟随最新一行（tail -f 的读法）；
//!    往上翻看历史时放手，翻回底部继续跟。
//! 3. **全量可滚**：不再只留最近 100 条，虚拟列表只渲染视口内的十来行，
//!    几十万行也不会拖慢一帧。

use std::ops::Range;
use std::rc::Rc;

use gpui_kit::base::v_virtual_list;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::i18n::t as tr;
use crate::i18n::tf;
use crate::state::*;
use solishadow_core::FileKind;

/// 流水行高。虚拟列表的行高表必须与真实行逐像素一致，差一像素滚动时就会抖。
const FEED_ROW_H: f32 = 22.;
/// 流水视口高度。取 10 行整（10 × 22 = 220）+ 底部 8 px 内边距 = 228：
/// 视口正好被整行填满，滚到底时最上面那行不会被切掉半截露在页签下面。
const FEED_H: f32 = 228.;

/// 千分位：流水页签上的数字动辄五位数，不加逗号读不动。
fn th(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

impl AppState {
    pub(super) fn progress_feed(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let filter = self.progress.feed_filter;
        let sel = FeedFilter::ALL
            .iter()
            .position(|f| *f == filter)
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
        let filter_widget = Segmented::new("feed-filter", items, sel)
            .height(20.)
            .on_select(move |ix, _w, cx| {
                let f = FeedFilter::ALL[ix.min(FeedFilter::ALL.len() - 1)];
                this.update(cx, |s, cx| {
                    s.progress.feed_filter = f;
                    // 换页签一定回到"跟末行"：旧页签的滚动位置对新页签没有意义。
                    s.progress.feed_follow = true;
                    s.progress.feed_pin = true;
                    cx.notify();
                });
            });

        // 视口里只渲染可见的十来行，所以这里可以放心地每帧过滤一遍全表：
        // 便宜的是下标，贵的是行元素，行元素已经被虚拟列表挡住了。
        let idx: Rc<Vec<usize>> = Rc::new(
            self.feed
                .iter()
                .enumerate()
                .filter(|(_, r)| filter.matches(r.kind))
                .map(|(ix, _)| ix)
                .collect(),
        );
        let n = idx.len();
        if self.progress.feed_rows.len() != n {
            self.progress.feed_rows = Rc::new(vec![gpui::size(px(0.), px(FEED_ROW_H)); n]);
        }
        // 跟随末行：只在"来了新行 / 刚换页签"时把视口放到底，而不是每帧都放 ——
        // 每帧都放的话，滚轮刚把视口拉起来就会被下一帧拽回末行，根本翻不动。
        if self.progress.feed_follow && self.progress.feed_pin {
            self.progress.feed_scroll.scroll_to_bottom();
            self.progress.feed_pin = false;
        }

        let sizes = self.progress.feed_rows.clone();
        let rows_for_list = idx.clone();
        let list = v_virtual_list(
            cx.entity(),
            "feed-list",
            sizes,
            move |this: &mut AppState, range: Range<usize>, _w, cx| {
                range
                    .map(|pos| {
                        let ix = rows_for_list.get(pos).copied().unwrap_or(pos);
                        this.render_feed_row(ix, pos, cx)
                    })
                    .collect::<Vec<_>>()
            },
        )
        // 滚动句柄挂在页面状态上：虚拟列表每帧新建句柄，不接回旧句柄的话
        // 滚轮位移下一帧就归零，表现为"流水滚不动"。
        .track_scroll(&self.progress.feed_scroll);

        let t = tokens(cx);
        let body: AnyElement = if n == 0 {
            // 空态要区分"还没开扫"和"这一类确实没有记录"：
            // 扫描了几千个文件后「错误」页签仍写"还没有开扫"，会让人以为
            // 错误根本没被采集。数据里没有这一类，就明确说这一类为空。
            let msg = if self.scanning && self.stats.files_seen == 0 {
                "等待第一个文件…"
            } else if !self.scanning && self.stats.files_seen == 0 {
                "还没有开扫"
            } else if filter == FeedFilter::Error {
                "本次扫描没有读取失败"
            } else {
                "这一类暂时没有记录"
            };
            div()
                .h(px(FEED_H))
                .px_2()
                .pb_2()
                .text_size(px(11.))
                .line_height(relative(1.45))
                .text_color(t.muted_foreground)
                .child(tr(msg))
                .into_any_element()
        } else {
            // 滚轮自己接：虚拟列表在本机这套卡片布局里不消费滚轮事件
            // （同一份驱动打在结果页的组列表上能动，打在这里不动），
            // 所以把位移直接写进句柄，顺便在这里判定"用户是在翻历史还是在追末尾"。
            div()
                .id("feed-scroll")
                .test_support()
                .h(px(FEED_H))
                .px_2()
                .pb_2()
                .overflow_hidden()
                .on_scroll(cx.listener(|this, ev: &ScrollEvent, _w, cx| {
                    let dy = match ev.delta {
                        ScrollDelta::Pixels(p) => p.y,
                        ScrollDelta::Lines(p) => px(p.y * FEED_ROW_H * 3.),
                    };
                    let h = &this.progress.feed_scroll;
                    let max = h.max_offset().y;
                    let cur = h.offset().y;
                    let next = (cur + dy).clamp(-max, px(0.));
                    if next != cur {
                        h.set_offset(point(h.offset().x, next));
                    }
                    // 手指往上 = 看历史；贴到底 = 继续跟。中间留 12 px 余量，
                    // 免得一次惯性滚动把开关抖成反复横跳。
                    this.progress.feed_follow = next >= -max + px(12.);
                    this.progress.feed_pin = false;
                    cx.stop_propagation();
                    cx.notify();
                }))
                .child(div().size_full().child(list))
                .into_any_element()
        };

        let count = th(self.feed_counts.of(filter));
        let hint = tf("{} 条 · {}", &[&count, &tr(filter.hint())]);
        let follow_note = if self.progress.feed_follow {
            tr("跟随最后一行")
        } else {
            tr("已往上翻看 · 回到底部继续跟随")
        };

        let card = Card::with_id("feed-card-head", "文件流水")
            .body_pad(0., 0., 0., 0.)
            .right(head_note(cx, follow_note))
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
                            .child(filter_widget)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(11.))
                                    .line_height(relative(1.45))
                                    .text_color(t.muted_foreground)
                                    .child(hint),
                            ),
                    )
                    .child(body),
            );
        div()
            .id("feed-card")
            .test_support()
            .w_full()
            .child(card)
            .into_any_element()
    }

    /// 流水里的一行。只渲染视口内的行，所以按需取、按需克隆，不留引用。
    fn render_feed_row(&mut self, ix: usize, pos: usize, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let Some(row) = self.feed.get(ix).cloned() else {
            return div().into_any_element();
        };
        let (label, dot, strong) = match row.kind {
            FileKind::Candidate => ("候选", t.primary, true),
            FileKind::Unique => ("唯一", t.muted_foreground, false),
            FileKind::SkippedSmall => ("跳过", t.warn, false),
            FileKind::Error => ("错误", t.danger, false),
        };
        h_flex()
            .id(("feed-row", pos))
            .test_support()
            .aria_label(format!(
                "{} {} {}",
                tr(label),
                human(row.row.size),
                row.row.path.to_string_lossy()
            ))
            .w_full()
            .min_w_0()
            .h(px(FEED_ROW_H))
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
            )
            .into_any_element()
    }
}


