//! 对比页：同一组里两张图并排或拖动分割看细节。

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::i18n::t as tr;
use crate::state::*;

impl AppState {
    pub(crate) fn render_compare(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let Some(cmp) = self.cmp.current else {
            return div().into_any_element();
        };
        let Some(g) = self.selected_group() else {
            return div().into_any_element();
        };
        if g.files.len() < 2 {
            return div().into_any_element();
        }
        let files = g.files.clone();
        let ia = cmp.a.min(files.len() - 1);
        let ib = cmp.b.min(files.len() - 1);
        let (win_w, win_h) = self.frame;

        const PAD: f32 = 24.;
        const TOP: f32 = 56.;
        const STRIP: f32 = 112.;
        let area_w = (win_w - NAV_W - PAD * 2.).max(160.);
        let area_h = (win_h - TOP - STRIP).max(120.);
        let split_px = area_w * cmp.split;

        let fa = files[ia].clone();
        let fb = files[ib].clone();
        // 对比区必须给原图：缩略图在 64 px 级别就把差异抹平了，
        // 放大后看到的是缩略图插值，不是“两份内容到底哪里不一样”。
        // 缩略图只留在底部胶片条里（那边只用来选 A/B）。
        let img_a = fa.path.clone();
        let img_b = fb.path.clone();

        // 头：文件名 + 模式 + 关闭
        let mut head = h_flex()
            .h(px(TOP))
            .flex_shrink_0()
            .px_4()
            .gap_3()
            .items_center()
            .border_b_1()
            .border_color(t.border)
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("对比")),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child(format!("A · {}", fa.name)),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child(format!("B · {}", fb.name)),
            )
            .child(div().flex_1());

        for mode in CompareMode::ALL {
            let active = cmp.mode == mode;
            head = head.child(
                Button::new(("cmp-mode", mode as usize))
                    .label(tr(mode.label()))
                    .when(active, |b| b.primary())
                    .on_click(cx.listener(move |this, _, _, cx| this.set_compare_mode(mode, cx))),
            );
        }
        head = head.child(
            Button::new("cmp-close")
                .label(tr("关闭"))
                .on_click(cx.listener(|this, _, _, cx| this.close_compare(cx))),
        );

        // 图区
        let area = if cmp.mode == CompareMode::Split {
            let left = div()
                .absolute()
                .left_0()
                .top_0()
                .w(px(split_px))
                .h_full()
                .overflow_hidden()
                .child(
                    img(img_a.clone())
                        .w(px(area_w))
                        .h_full()
                        .object_fit(ObjectFit::Contain),
                );
            let right = div()
                .absolute()
                .left(px(split_px))
                .top_0()
                .w(px(area_w - split_px))
                .h_full()
                .overflow_hidden()
                .child(
                    img(img_b.clone())
                        .w(px(area_w))
                        .h_full()
                        .ml(px(-split_px))
                        .object_fit(ObjectFit::Contain),
                );
            let divider = div()
                .id("cmp-slider")
                .test_support()
                .absolute()
                .left(px(split_px - 1.))
                .top_0()
                .w(px(2.))
                .h_full()
                .bg(t.primary);

            div()
                .relative()
                .w(px(area_w))
                .h(px(area_h))
                .rounded(px(10.))
                .overflow_hidden()
                .bg(t.muted)
                .border_1()
                .border_color(t.border)
                .child(left)
                .child(right)
                .child(divider)
                .on_mouse_move(cx.listener(move |this, ev: &MouseMoveEvent, _w, cx| {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        let x = f32::from(ev.position.x) - (NAV_W + PAD);
                        this.set_compare_split(x / area_w, cx);
                    }
                }))
        } else {
            let half = (area_w - 8.) / 2.;
            h_flex()
                .w(px(area_w))
                .h(px(area_h))
                .gap_2()
                .child(
                    div()
                        .w(px(half))
                        .h_full()
                        .rounded(px(10.))
                        .overflow_hidden()
                        .bg(t.muted)
                        .border_1()
                        .border_color(t.border)
                        .child(
                            img(img_a.clone())
                                .w_full()
                                .h_full()
                                .object_fit(ObjectFit::Contain),
                        ),
                )
                .child(
                    div()
                        .w(px(half))
                        .h_full()
                        .rounded(px(10.))
                        .overflow_hidden()
                        .bg(t.muted)
                        .border_1()
                        .border_color(t.border)
                        .child(
                            img(img_b.clone())
                                .w_full()
                                .h_full()
                                .object_fit(ObjectFit::Contain),
                        ),
                )
        };

        // 底部缩略图条：点一下决定它是 A 还是 B。
        let mut strip = h_flex()
            .h(px(STRIP - 24.))
            .w(px(area_w))
            .gap_2()
            .items_center()
            .overflow_hidden();

        for (ix, f) in files.iter().enumerate() {
            let is_a = ix == ia;
            let is_b = ix == ib;
            let border = if is_a {
                t.primary
            } else if is_b {
                t.warn
            } else {
                t.border
            };
            self.ensure_thumb(&f.path, f.size, f.mtime, cx);
            let strip_src = self.image_for(&f.path);
            let badge = if is_a {
                "A"
            } else if is_b {
                "B"
            } else {
                ""
            };
            strip = strip.child(
                v_flex()
                    .gap_1()
                    .items_center()
                    .child(
                        div()
                            .id(("thumb", ix))
                            .relative()
                            .w(px(64.))
                            .h(px(64.))
                            .rounded(px(6.))
                            .overflow_hidden()
                            .border_1()
                            .border_color(border)
                            .bg(t.muted)
                            .on_click(cx.listener(move |this, _ev: &ClickEvent, _, cx| {
                                this.set_compare_side(true, ix, cx);
                            }))
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(move |this, _ev, _, cx| {
                                    this.set_compare_side(false, ix, cx);
                                }),
                            )
                            .child(
                                img(strip_src)
                                    .w_full()
                                    .h_full()
                                    .object_fit(ObjectFit::Cover),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left_0()
                                    .top_0()
                                    .px_1()
                                    .bg(t.background)
                                    .text_xs()
                                    .text_color(border)
                                    .child(badge.to_string()),
                            ),
                    )
                    .child(
                        div()
                            .w(px(64.))
                            .truncate()
                            .text_xs()
                            .text_color(t.muted_foreground)
                            .child(f.name.clone()),
                    ),
            );
        }

        v_flex()
            .size_full()
            .min_h_0()
            .min_w_0()
            .bg(t.background)
            .text_color(t.foreground)
            .child(head)
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .p(px(PAD))
                    .gap_3()
                    .items_center()
                    .child(
                        div().id("cmp-stage").test_support().child(area),
                    )
                    .child(strip),
            )
            .into_any_element()
    }

    // ── 缓存与索引 ─────────────────────────────────────────────────────
}
