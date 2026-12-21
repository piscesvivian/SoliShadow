//! 规则栏：五条保留规则芯片 + 保护区标签（只做反映，不再是保护区入口）。
//!
//! 规则即视图：点芯片就开关该条规则并全库重算；保护区标签的 × 直接解除保护。

use gpui_kit::component::tag::Tag;
use gpui_kit::component::h_flex;
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::tokens::tokens;
use crate::i18n::t as tr;
use crate::state::{AppState, KeepRule};

/// 规则栏定高（原型 43 px）。
const RULE_BAR_H: f32 = 43.;

impl AppState {
    pub(crate) fn render_rule_bar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let mut bar = h_flex()
            .id("rules-bar")
            .test_support()
            .h(px(RULE_BAR_H))
            .min_h_0()
            .flex_shrink_0()
            .overflow_hidden()
            .px_4()
            .gap_2()
            .items_center()
            .border_b_1()
            .border_color(t.border)
            .child(
                div()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child(tr("保留策略")),
            );

        // 规则芯片：点一下就开关，全库重算 —— 规则即视图。
        for rule in KeepRule::ALL {
            let on = self.rules.on(rule);
            bar = bar.child(
                h_flex()
                    .id(("rule", rule.ord()))
                    .test_support()
                    .flex_shrink_0()
                    .gap_1()
                    .items_center()
                    .px_2()
                    .py_1()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(if on { t.primary } else { t.border })
                    .bg(if on { t.sel } else { t.muted })
                    .text_xs()
                    .text_color(if on { t.primary } else { t.muted_foreground })
                    .aria_label(format!(
                        "{} {} {}：{}",
                        tr("规则"),
                        rule.ord(),
                        tr(rule.label()),
                        tr(rule.hint())
                    ))
                    .test_support()
                    .hover(|s| s.border_color(t.primary))
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_rule(rule, cx)))
                    .child(
                        div()
                            .text_xs()
                            .text_color(if on { t.primary } else { t.muted_foreground })
                            .child(rule.ord().to_string()),
                    )
                    .child(div().child(tr(rule.label())))
                    .child(
                        div()
                            .size(px(6.))
                            .rounded_full()
                            .bg(if on { t.primary } else { t.background }),
                    ),
            );
        }

        // 保护区标签：原型把「保护 <目录> ×」摆在规则芯片右边的同一行里，
        // 标签由组件库 `Tag` 给（closable 的 × 放在标签内部）。
        bar = bar.child(div().w(px(1.)).h(px(20.)).bg(t.border));
        bar = bar.child(
            div()
                .flex_shrink_0()
                .text_xs()
                .text_color(t.muted_foreground)
                .child(tr("保护")),
        );
        let mut dirs: Vec<_> = self.protected.iter().cloned().collect();
        dirs.sort();
        if dirs.is_empty() {
            bar = bar.child(
                div()
                    .id("protect-empty")
                    .flex_shrink_0()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .test_support()
                    .child(tr("未设置 · 在扫描位置行点锁形按钮")),
            );
        }
        for (ix, dir) in dirs.into_iter().enumerate() {
            let label = dir.to_string_lossy().to_string();
            let d = dir.clone();
            bar = bar.child(
                div()
                    .id(("protect-tag", ix))
                    .flex_shrink_0()
                    .aria_label(label.clone())
                    .test_support()
                    .child(
                        Tag::secondary().child(
                            h_flex()
                                .items_center()
                                .gap_1()
                                .max_w(px(180.))
                                .child(div().min_w_0().truncate().child(label))
                                .child(
                                    div()
                                        .id(("rm-protect", ix))
                                        .px_1()
                                        .rounded(px(4.))
                                        .test_support()
                                        .hover(|s| s.bg(t.border))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.protect_dir(d.clone(), cx);
                                        }))
                                        .child("×"),
                                ),
                        ),
                    ),
            );
        }

        bar = bar.child(div().flex_1()).child(
            div()
                .min_w_0()
                .truncate()
                .text_xs()
                .text_color(t.muted_foreground)
                .child(self.rules.summary()),
        );

        bar.into_any_element()
    }
}
