//! 相似图页的空态与右列详情：以结果页的组详情为基准。
//!
//! 相似组没有「保留 / 删除」语义，所以结构是：组标题 + 副行、文件卡栅格、
//! 当前聚焦那一张的属性键值。卡片列宽按窗口算，不依赖 `flex_wrap` 在固定宽
//! 子项上的换行行为（结果页踩过同一个坑）。

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::description_list::DescriptionList;
use gpui_kit::component::{Disableable as _, Size, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::i18n::t as tr;
use crate::i18n::tf;
use crate::pages::results::util::{middle_path, tail_dir, unix_time};
use crate::state::*;

use super::list::SIM_LIST_W;

impl AppState {
    pub(super) fn sim_empty(
        &mut self,
        cx: &mut Context<Self>,
        title: &'static str,
        hint: String,
        action: Option<&'static str>,
    ) -> AnyElement {
        let mut empty = EmptyState::new(tr(title), hint)
            .title_size(14.)
            .hint_width(420.);
        if let Some(label) = action {
            empty = empty.child(
                Button::new("sim-run")
                    .label(tr(label))
                    .primary()
                    .disabled(self.sim.images.is_empty())
                    .on_click(cx.listener(|this, _, _, cx| this.start_similar(cx))),
            );
        } else if !self.similar {
            empty = empty.child(
                Button::new("sim-goto-setup")
                    .label(tr("去扫描设置"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.page = Page::Setup;
                        cx.notify();
                    })),
            );
        }
        empty.into_any_element()
    }

    // ── 列表 + 详情 ────────────────────────────────────────────────────

    pub(super) fn render_sim_detail(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let Some(g) = self.selected_sim_group().cloned() else {
            return div().into_any_element();
        };
        if g.files.is_empty() {
            return div().into_any_element();
        }
        let (lo, hi) = g.similarity_range();
        let lead = g.files[0].clone();
        let focus_ix = self.focus_file.min(g.files.len() - 1);

        // 详情面板宽度 = 窗口 - 导航 - 左栏 - 滚动条/内边距；按它算列数，
        // 避免固定 200 px 卡片把右缘顶出屏幕。
        let detail_w = (self.frame.0 - NAV_W - SIM_LIST_W - 32. - 10.).max(240.);
        let cols = (((detail_w + 12.) / (168. + 12.)).floor() as usize)
            .max(1)
            .min(g.files.len());
        let tile_w = (detail_w - 12. * (cols.saturating_sub(1)) as f32) / cols as f32;
        let mut grid = h_flex()
            .flex_wrap()
            .gap_3()
            .items_start()
            .w(px(detail_w))
            .min_w_0();

        for (fi, f) in g.files.iter().enumerate() {
            self.ensure_thumb(&f.path, f.size, f.mtime, cx);
            let src = self.thumbs.get(&f.path).cloned();
            let pct = g.similarity(fi);
            let dims = g
                .pixels(fi)
                .map(|(w, h)| format!("{w}×{h}"))
                .unwrap_or_else(|| tr("尺寸未知").to_string());
            let path = f.path.clone();
            let dir = f.path.parent().map(|p| p.to_path_buf());
            let ctx_path = f.path.clone();
            let focused = fi == focus_ix;
            let visual = match src {
                Some(src) => img(src)
                    .w_full()
                    .h_full()
                    .object_fit(ObjectFit::Cover)
                    .into_any_element(),
                None => Skeleton::fill().into_any_element(),
            };
            grid = grid.child(
                FileCard::new(
                    ("sim-tile", fi),
                    tf("{} 相似度 {}%", &[&f.name, &pct]),
                )
                .visual(visual)
                .width(tile_w)
                .thumb_ratio(4. / 3.)
                .name(f.name.clone())
                .sub(tail_dir(&f.dir, 2))
                .focused(focused)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.focus_file = fi;
                    cx.notify();
                }))
                .on_right_click(cx.listener(move |this, e: &MouseUpEvent, _, cx| {
                    this.open_ctx_menu(
                        ctx_path.clone(),
                        f32::from(e.position.x),
                        f32::from(e.position.y),
                        cx,
                    );
                }))
                .child(
                    h_flex()
                        .gap_1()
                        .items_center()
                        .child(
                            StatusTag::new(if fi == 0 {
                                tr("领队").to_string()
                            } else {
                                format!("{pct}%")
                            })
                            .pad(4., 0.)
                            .radius(4.),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(t.muted_foreground)
                                .child(dims),
                        )
                        .child(div().flex_1()),
                )
                .child(
                    h_flex()
                        .gap_1()
                        .child(
                            Button::new(("sim-reveal", fi))
                                .small()
                                .ghost()
                                .label(tr("显示"))
                                .tooltip(tr("在资源管理器中显示"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.reveal(&path, cx);
                                })),
                        )
                        .child(
                            Button::new(("sim-protect", fi))
                                .small()
                                .ghost()
                                .label(tr("保护此文件夹"))
                                .disabled(dir.is_none())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(d) = dir.clone() {
                                        this.protect_dir(d, cx);
                                    }
                                })),
                        ),
                ),
            );
        }

        let f = &g.files[focus_ix];
        let pct = g.similarity(focus_ix);
        let dims = g
            .pixels(focus_ix)
            .map(|(w, h)| format!("{w} × {h} px"))
            .unwrap_or_else(|| tr("尺寸未知").to_string());
        let mtime = f
            .mtime
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let sim_value: AnyElement = if focus_ix == 0 {
            div()
                .text_color(t.muted_foreground)
                .child(tr("领队（基准）"))
                .into_any_element()
        } else {
            div().child(format!("{pct}%")).into_any_element()
        };
        let label = |text: &'static str| {
            div()
                .text_size(px(12.))
                .text_color(t.muted_foreground)
                .child(tr(text))
                .into_any_element()
        };
        let value = |el: AnyElement| {
            div()
                .w_full()
                .text_right()
                .text_size(px(12.))
                .child(el)
                .into_any_element()
        };
        let text_value = |s: String| value(div().child(s).into_any_element());
        let rows = v_flex()
            .id("sim-rows")
            .test_support()
            .w_full()
            .gap(px(6.))
            .border_t_1()
            .border_color(t.border)
            .pt_3()
            .child(
                DescriptionList::horizontal()
                    .columns(1)
                    .bordered(false)
                    .label_width(px(72.))
                    .with_size(Size::XSmall)
                    .item(label("相似度"), value(sim_value), 1)
                    .item(label("尺寸"), text_value(dims), 1)
                    .item(label("体积"), text_value(human(f.size)), 1)
                    .item(
                        label("路径"),
                        value(
                            div()
                                .min_w_0()
                                .truncate()
                                .child(middle_path(&f.path, 3))
                                .into_any_element(),
                        ),
                        1,
                    )
                    .item(label("修改时间"), text_value(unix_time(mtime)), 1),
            );

        v_flex()
            // 真正能滚的是这一块（外层 `sim-detail` 只是分栏面板）：
            // 给它自己的 id，`scroll id:sim-detail-scroll` 才能断言"滚到底"。
            .id("sim-detail-scroll")
            .test_support()
            .h_full()
            .w_full()
            .flex_shrink_0()
            .min_w_0()
            .overflow_y_scroll()
            .p_4()
            .gap_3()
            .child(
                v_flex()
                    .gap_1()
                    .pb_3()
                    .border_b_1()
                    .border_color(t.border)
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("{} · {}", tr("相似组"), lead.name)),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .text_xs()
                            .text_color(t.muted_foreground)
                            .child(tf(
                                "{} {} · {} {}–{}% · {}：{}",
                                &[
                                    &g.files.len(),
                                    &tr("张"),
                                    &tr("相似度"),
                                    &lo,
                                    &hi,
                                    &tr("领队"),
                                    &lead.name,
                                ],
                            )),
                    ),
            )
            .child(grid)
            .child(
                v_flex()
                    .w_full()
                    .min_w_0()
                    .gap_1()
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(f.name.clone()),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(12.))
                            .text_color(t.muted_foreground.opacity(0.8))
                            .child(middle_path(&f.path, 3)),
                    ),
            )
            .child(rows)
            .into_any_element()
    }
}
