//! 外观卡：主题三态分段 + 主题预览小窗 + 一句说明。

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::i18n::t as tr;
use crate::prefs::ThemePref;
use crate::state::*;

use super::util::{note_small, seg_slot};

impl AppState {
    /// 外观卡：卡头右侧"立即生效"，卡身 = 主题行 + 预览 + 说明（间距 12 / 8）。
    pub(super) fn look_card(&mut self, cx: &mut Context<Self>) -> AnyElement {
        Card::with_id("head-look", "外观")
            .right(head_note(cx, tr("立即生效")))
            .child(
                v_flex()
                    .w_full()
                    .gap_0()
                    .child(self.theme_row(cx))
                    .child(self.theme_preview(cx))
                    .child(note_small(
                        cx,
                        "look-note",
                        tr("主题只改配色，不改布局与字号；偏好保存到本机，下次启动沿用。"),
                    )),
            )
            .into_any_element()
    }

    /// 主题三态：分段控件（每项带 driver id）+ 标签 56。
    fn theme_row(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let selected = ThemePref::ALL
            .iter()
            .position(|p| self.prefs.theme == *p)
            .unwrap_or(0);
        let items: Vec<(ElementId, SharedString)> = ThemePref::ALL
            .iter()
            .map(|p| {
                let id = match p {
                    ThemePref::Auto => "pref-theme-auto",
                    ThemePref::Dark => "pref-theme-dark",
                    ThemePref::Light => "pref-theme-light",
                };
                (ElementId::from(id), tr(p.label()))
            })
            .collect();
        let theme_entity = cx.entity();
        let seg = Segmented::new("pref-theme-seg", items, selected)
            .fill()
            .height(26.)
            .on_select(move |ix, window, cx| {
                let p = ThemePref::ALL[ix];
                theme_entity.update(cx, |this, cx| this.set_theme(p, window, cx));
            })
            .into_any_element();
        FieldRow::label("theme-row", tr("主题"))
            .control(seg_slot("theme-seg", seg))
            .into_any_element()
    }

    /// 主题预览：用当前主题的 token 画一个小窗，切主题立即换色。
    /// 尺寸照原型 `.theme-preview`：上间距 12，标题条 26，主体 112（导航 28），底注 6/10。
    fn theme_preview(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let resolved = if self.resolved_dark() { "深色" } else { "浅色" };
        let caption = match self.prefs.theme {
            ThemePref::Auto => format!("{} · {}（{}）", tr("预览"), tr("跟随系统"), tr(resolved)),
            p => format!("{} · {}", tr("预览"), tr(p.label())),
        };

        let mut rail = v_flex()
            .id("tp-rail")
            .test_support()
            .w(px(28.))
            .flex_shrink_0()
            .gap(px(5.))
            .py(px(8.))
            .px(px(7.))
            .bg(t.surface)
            .border_r_1()
            .border_color(t.border);
        for i in 0..4 {
            rail = rail.child(
                div()
                    .h(px(6.))
                    .rounded(px(2.))
                    .bg(if i == 0 { t.primary } else { t.border_strong }),
            );
        }

        let mut dots = h_flex().gap(px(6.));
        for _ in 0..3 {
            dots = dots.child(div().size(px(6.)).rounded_full().bg(t.border_strong));
        }

        v_flex()
            .id("theme-preview")
            .test_support()
            .mt_3()
            .border_1()
            .border_color(t.border)
            .rounded(px(6.))
            .overflow_hidden()
            .bg(t.background)
            .child(
                h_flex()
                    .id("tp-bar")
                    .test_support()
                    .h(px(26.))
                    .flex_shrink_0()
                    .items_center()
                    .gap(px(6.))
                    .px(px(8.))
                    .bg(t.surface)
                    .border_b_1()
                    .border_color(t.border)
                    .child(dots)
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(t.muted_foreground)
                            .child(tr("孤影 — 图片去重")),
                    ),
            )
            .child(
                h_flex()
                    .id("tp-body")
                    .test_support()
                    .h(px(112.))
                    .flex_shrink_0()
                    .items_stretch()
                    .child(rail)
                    .child(
                        v_flex()
                            .id("tp-main")
                            .test_support()
                            .flex_1()
                            .min_w_0()
                            .gap(px(6.))
                            .px(px(12.))
                            .py(px(10.))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .line_height(relative(1.45))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.foreground)
                                    .child(tr("重复结果")),
                            )
                            .child(tp_line(t.border_strong, 1.))
                            .child(
                                v_flex()
                                    .id("tp-card")
                                    .test_support()
                                    .gap(px(5.))
                                    .py(px(7.))
                                    .px(px(9.))
                                    .border_1()
                                    .border_color(t.border)
                                    .rounded(px(4.))
                                    .bg(t.surface)
                                    .child(tp_line(t.border_strong, 1.))
                                    .child(tp_line(t.border_strong, 0.62)),
                            )
                            .child(
                                h_flex().w_full().child(
                                    div()
                                        .id("tp-btn")
                                        .test_support()
                                        .px(px(9.))
                                        .py(px(3.))
                                        .rounded(px(4.))
                                        .bg(t.primary)
                                        .text_color(t.primary_fg)
                                        .text_size(px(10.))
                                        .line_height(relative(1.45))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(tr("移入回收站…")),
                                ),
                            ),
                    ),
            )
            .child(
                div()
                    .id("tp-cap")
                    .test_support()
                    .py(px(6.))
                    .px(px(10.))
                    .border_t_1()
                    .border_color(t.border)
                    .bg(t.surface)
                    .text_size(px(11.))
                    .line_height(relative(1.45))
                    .text_color(t.muted_foreground)
                    .child(caption),
            )
            .into_any_element()
    }
}

/// 预览小窗里的一根"文字占位条"：高 5、圆角 2，宽度按父级百分比。
fn tp_line(color: Hsla, width: f32) -> AnyElement {
    div()
        .h(px(5.))
        .w(relative(width))
        .rounded(px(2.))
        .bg(color)
        .into_any_element()
}
