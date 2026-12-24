//! 规则栏：五条保留规则芯片 + 保护区标签（只做反映，不再是保护区入口）。
//!
//! 规则即视图：点芯片就开关该条规则并全库重算；保护区标签的 × 直接解除保护。
//!
//! 宽度不够时**按优先级让位**（英文标签比中文长一截，1024 宽最明显）：
//! 右侧那句「先满足者胜：…」→「保留策略」标题 → 分隔线与「保护」标题 →
//! 把保护区标签收成目录名 → 最后才换成两行（规则一行、保护区一行）。
//! 芯片与保护区目录本身永不隐藏：前者是按钮，后者是唯一能解除保护的地方。
//! 取舍只认实测文案宽度（[`text_w`]），不靠字符数猜。

use gpui_kit::component::tag::Tag;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::NAV_W;
use super::tokens::{text_w, tokens};
use crate::app::design::{control, fs, radius};
use crate::i18n::t as tr;
use crate::state::{AppState, KeepRule};

/// 规则栏定高（原型 43 px）。
const RULE_BAR_H: f32 = 43.;
/// 换成两行时的高度：上下 8 + 26 + 行间 8 + 26 = 76。
const RULE_BAR_STACK_H: f32 = 76.;
/// 左右内边距（px_4）与块间距（gap_2）。
const PAD_X: f32 = 16.;
const GAP: f32 = 8.;
/// `Tag` 的左右内边距（10+10）与 1 px 边框。
const TAG_PAD: f32 = 22.;
/// 标签里 × 的占位（× 两侧 4 px 内边距 + 字形）。
const TAG_INNER: f32 = 20.;
/// 标签里目录名的宽度上限（宽窗口显示全路径，窄窗口只显示目录名）。
const TAG_MAX: f32 = 180.;
const TAG_SHORT_MAX: f32 = 120.;
/// 右侧摘要至少要有这么宽才值得留（再窄就只剩几个字，不如让给标签）。
const SUMMARY_MIN_W: f32 = 96.;
/// 单块兜底余量：文本节点各自向上取整，排版宽度会比实测窄 1–2 px。
const SLACK: f32 = 1.5;
/// 排版误差的安全余量，避免右边框被顶出去。
const SAFETY: f32 = 6.;

impl AppState {
    pub(crate) fn render_rule_bar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = tokens(cx);
        let mut dirs: Vec<_> = self.protected.iter().cloned().collect();
        dirs.sort();

        // ── 宽度与取舍 ────────────────────────────────────────────────
        let widths = RulesWidths {
            inner: (self.frame.0 - NAV_W - PAD_X * 2. - SAFETY).max(0.),
            label: text_w(window, &tr("保留策略"), fs::SM, FontWeight::NORMAL) + SLACK,
            chips: KeepRule::ALL
                .iter()
                .map(|rule| chip_w(window, *rule, self.rules.on(*rule)))
                .collect(),
            caption: 1. + GAP + text_w(window, &tr("保护"), fs::SM, FontWeight::NORMAL) + SLACK,
            tags_full: dirs
                .iter()
                .map(|d| tag_w(window, &d.to_string_lossy(), TAG_MAX))
                .collect(),
            tags_short: dirs
                .iter()
                .map(|d| tag_w(window, &short_dir(d), TAG_SHORT_MAX))
                .collect(),
            empty: text_w(
                window,
                &tr("未设置 · 在扫描位置行点锁形按钮"),
                fs::SM,
                FontWeight::NORMAL,
            ) + SLACK,
        };
        let fit = widths.fit();

        // ── 零件：标题、芯片、分隔与保护区标签 ────────────────────────
        let label_el = div()
            .flex_shrink_0()
            .text_size(px(fs::SM))
            .text_color(t.muted_foreground)
            .child(tr("保留策略"));

        // 规则芯片：点一下就开关，全库重算 —— 规则即视图。
        // 尺寸照原型 `.chip`：26 高、左右 8、圆角 4、12 号字；序号是 15 px 方块，
        // 开启时方块填主色、右侧出一个 5 px 成功色圆点，底色用 --primary-soft。
        let chips: Vec<AnyElement> = KeepRule::ALL
            .iter()
            .map(|rule| {
                let rule = *rule;
                let on = self.rules.on(rule);
                h_flex()
                    .id(("rule", rule.ord()))
                    .test_support()
                    .flex_shrink_0()
                    .gap(px(control::CHIP_GAP))
                    .items_center()
                    .h(px(control::CHIP_H))
                    .px(px(control::CHIP_PAD))
                    .rounded(px(radius::SM))
                    .border_1()
                    .border_color(if on {
                        t.primary.opacity(0.45)
                    } else {
                        t.border_strong
                    })
                    .when(on, |el| el.bg(t.primary_soft))
                    .text_size(px(fs::SM))
                    .text_color(if on { t.foreground } else { t.muted_foreground })
                    .aria_label(format!(
                        "{} {} {}：{}",
                        tr("规则"),
                        rule.ord(),
                        tr(rule.label()),
                        tr(rule.hint())
                    ))
                    .hover(|s| s.bg(t.muted).text_color(t.foreground))
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_rule(rule, cx)))
                    .child(
                        div()
                            .size(px(control::CHIP_ORD))
                            .flex_shrink_0()
                            .rounded(px(3.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(control::CHIP_ORD_FS))
                            .bg(if on { t.primary } else { t.muted })
                            .text_color(if on { t.primary_fg } else { t.faint })
                            .child(rule.ord().to_string()),
                    )
                    .child(div().child(tr(rule.label())))
                    .when(on, |el| {
                        el.child(
                            div()
                                .size(px(control::CHIP_DOT))
                                .flex_shrink_0()
                                .rounded_full()
                                .bg(t.success),
                        )
                    })
                    .into_any_element()
            })
            .collect();

        // 保护区标签：原型把「保护 <目录> ×」摆在规则芯片右边的同一行里，
        // 标签由组件库 `Tag` 给（closable 的 × 放在标签内部）。
        // 窄窗口下只留目录名（全路径仍在 aria-label 里，验收按它取文案）。
        let tags: Vec<AnyElement> = dirs
            .iter()
            .enumerate()
            .map(|(ix, dir)| {
                let full = dir.to_string_lossy().to_string();
                let label = if fit.short {
                    short_dir(dir)
                } else {
                    full.clone()
                };
                let max_inner = if fit.short { TAG_SHORT_MAX } else { TAG_MAX };
                let d = dir.clone();
                div()
                    .id(("protect-tag", ix))
                    .flex_shrink_0()
                    .aria_label(full)
                    .test_support()
                    .child(
                        Tag::secondary().child(
                            h_flex()
                                .items_center()
                                .gap_1()
                                .max_w(px(max_inner))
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
                    )
                    .into_any_element()
            })
            .collect();

        let mut protected_row = h_flex().items_center().gap(px(GAP));
        if fit.caption {
            protected_row = protected_row
                .child(div().flex_shrink_0().w(px(1.)).h(px(16.)).bg(t.border))
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(fs::SM))
                        .text_color(t.muted_foreground)
                        .child(tr("保护")),
                );
        }
        if dirs.is_empty() {
            protected_row = protected_row.child(
                div()
                    .id("protect-empty")
                    .flex_shrink_0()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .test_support()
                    .child(tr("未设置 · 在扫描位置行点锁形按钮")),
            );
        } else {
            protected_row = protected_row.children(tags);
        }

        // ── 排版：一行放不下就换成两行（规则一行、保护区一行）──────────
        if fit.stack {
            return v_flex()
                .id("rules-bar")
                .test_support()
                .w_full()
                .h(px(RULE_BAR_STACK_H))
                .min_h_0()
                .flex_shrink_0()
                .overflow_hidden()
                .justify_center()
                .px(px(PAD_X))
                .py(px(GAP))
                .gap(px(GAP))
                .border_b_1()
                .border_color(t.border)
                .child(
                    h_flex()
                        .h(px(control::CHIP_H))
                        .items_center()
                        .gap(px(GAP))
                        .when(fit.label, |el| el.child(label_el))
                        .children(chips),
                )
                .child(protected_row)
                .into_any_element();
        }

        h_flex()
            .id("rules-bar")
            .test_support()
            .h(px(RULE_BAR_H))
            .min_h_0()
            .flex_shrink_0()
            .overflow_hidden()
            .px(px(PAD_X))
            .gap(px(GAP))
            .items_center()
            .border_b_1()
            .border_color(t.border)
            .when(fit.label, |el| el.child(label_el))
            .children(chips)
            .child(protected_row)
            .when(fit.summary, |el| {
                el.child(div().flex_1().min_w_0()).child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(fs::XS))
                        .text_color(t.faint)
                        .child(self.rules.summary()),
                )
            })
            .into_any_element()
    }
}

/// 规则栏各段的**实测**宽度（DIP）。
struct RulesWidths {
    /// 左右内边距之间的可用宽度。
    inner: f32,
    /// 「保留策略」标题。
    label: f32,
    /// 五个规则芯片（含开 / 关两种状态的宽度差）。
    chips: Vec<f32>,
    /// 分隔线 + 「保护」标题。
    caption: f32,
    /// 保护区标签：全路径 / 只留目录名。
    tags_full: Vec<f32>,
    tags_short: Vec<f32>,
    /// 没有保护区时的那句「未设置…」。
    empty: f32,
}

#[derive(Clone, Copy, Debug)]
struct RulesFit {
    label: bool,
    caption: bool,
    /// 保护区标签是否收成目录名。
    short: bool,
    /// 右侧摘要是否留。
    summary: bool,
    /// 是否换成两行。
    stack: bool,
}

impl RulesWidths {
    /// 一行排下来要占多宽（含块间距与可选的摘要）。
    fn row_w(&self, label: bool, caption: bool, short: bool, summary: bool) -> f32 {
        let mut items: Vec<f32> = Vec::new();
        if label {
            items.push(self.label);
        }
        items.extend(self.chips.iter().copied());
        if caption {
            items.push(self.caption);
        }
        if self.tags_full.is_empty() {
            items.push(self.empty);
        } else if short {
            items.extend(self.tags_short.iter().copied());
        } else {
            items.extend(self.tags_full.iter().copied());
        }
        let mut total: f32 = items.iter().sum();
        total += GAP * (items.len() as f32 - 1.).max(0.);
        if summary {
            total += GAP + SUMMARY_MIN_W;
        }
        total
    }

    /// 两行排下来的宽度：取两行里更宽的那行。
    fn stack_w(&self, label: bool, caption: bool, short: bool) -> f32 {
        let mut top: Vec<f32> = Vec::new();
        if label {
            top.push(self.label);
        }
        top.extend(self.chips.iter().copied());
        let top_w = top.iter().sum::<f32>() + GAP * (top.len() as f32 - 1.).max(0.);

        let mut bottom: Vec<f32> = Vec::new();
        if caption {
            bottom.push(self.caption);
        }
        if self.tags_full.is_empty() {
            bottom.push(self.empty);
        } else if short {
            bottom.extend(self.tags_short.iter().copied());
        } else {
            bottom.extend(self.tags_full.iter().copied());
        }
        let bottom_w = bottom.iter().sum::<f32>() + GAP * (bottom.len() as f32 - 1.).max(0.);
        top_w.max(bottom_w)
    }

    /// 按优先级挑一档排得下的版式。
    fn fit(&self) -> RulesFit {
        // (label, caption, short, summary, stack)：从信息最全往下让。
        // 换成两行后第二行通常很空，所以先试全路径标签，再试目录名。
        const ORDER: [(bool, bool, bool, bool, bool); 9] = [
            (true, true, false, true, false),
            (true, true, false, false, false),
            (false, true, false, false, false),
            (false, false, false, false, false),
            (false, false, true, false, false),
            (true, true, false, false, true),
            (false, true, false, false, true),
            (true, true, true, false, true),
            (false, true, true, false, true),
        ];
        for (label, caption, short, summary, stack) in ORDER {
            let w = if stack {
                self.stack_w(label, caption, short)
            } else {
                self.row_w(label, caption, short, summary)
            };
            if w <= self.inner {
                return RulesFit {
                    label,
                    caption,
                    short,
                    summary,
                    stack,
                };
            }
        }
        // 极窄窗口：两行 + 目录名，仍然是「看得见、点得到」的一版。
        RulesFit {
            label: false,
            caption: true,
            short: true,
            summary: false,
            stack: true,
        }
    }
}

/// 标签只留目录名（`D:\照片母本` → `照片母本`）；盘符根没有目录名时退回全路径。
fn short_dir(dir: &std::path::Path) -> String {
    dir.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| dir.to_string_lossy().to_string())
}

/// 芯片宽度：左右内边距 + 序号方块 + 间距 + 文案 +（开启时）圆点 + 边框。
fn chip_w(window: &Window, rule: KeepRule, on: bool) -> f32 {
    control::CHIP_PAD * 2.
        + control::CHIP_ORD
        + control::CHIP_GAP
        + text_w(window, &tr(rule.label()), fs::SM, FontWeight::NORMAL)
        + if on {
            control::CHIP_GAP + control::CHIP_DOT
        } else {
            0.
        }
        + 2.
        + SLACK
}

/// 保护区标签宽度：Tag 的左右内边距 + 目录名（有上限）+ ×。
fn tag_w(window: &Window, text: &str, max_inner: f32) -> f32 {
    TAG_PAD + (text_w(window, text, fs::SM, FontWeight::NORMAL) + TAG_INNER).min(max_inner) + SLACK
}

#[cfg(test)]
mod tests {
    // 只取用到的几项：`use super::*` 会把 `gpui::test` 一起带进来，
    // 把内建的 `#[test]` 盖掉（属性宏展开成异步用例，直接撞递归上限）。
    use super::{RulesFit, RulesWidths, SAFETY};
    use crate::app::NAV_W;

    fn viewports() -> Vec<(f32, f32)> {
        [1024., 1280., 1440.]
            .into_iter()
            .map(|w| (w, w - NAV_W - 32. - SAFETY))
            .collect()
    }

    /// 实测宽度快照：芯片 / 标签取自 1024、1280 两种语言的实际排版，
    /// 标签只给一组（验收演示里就是一个保护区）。
    fn widths(inner: f32, en: bool, tags: usize, empty: bool) -> RulesWidths {
        let (label, chips, caption, tag_full, tag_short, empty_note) = if en {
            (60., vec![143., 129., 144., 140., 99.], 62., 110., 90., 218.)
        } else {
            (48., vec![110., 110., 122., 87., 87.], 41., 110., 90., 200.)
        };
        RulesWidths {
            inner,
            label,
            chips,
            caption,
            tags_full: if empty { vec![] } else { vec![tag_full; tags] },
            tags_short: if empty { vec![] } else { vec![tag_short; tags] },
            empty: if empty { empty_note } else { 0. },
        }
    }

    fn used_w(w: &RulesWidths, fit: &RulesFit) -> f32 {
        if fit.stack {
            w.stack_w(fit.label, fit.caption, fit.short)
        } else {
            w.row_w(fit.label, fit.caption, fit.short, fit.summary)
        }
    }

    fn check(w: &RulesWidths, fit: &RulesFit, case: &str) {
        let used = used_w(w, fit);
        assert!(
            used <= w.inner + 0.01,
            "{case} 排不下：used={used} inner={} fit={fit:?}",
            w.inner
        );
        // 保护区标签（或「未设置」说明）必须留着：它是唯一能解除保护的地方。
        let kept = if fit.short {
            &w.tags_short
        } else {
            &w.tags_full
        };
        let visible = !kept.is_empty() || w.empty > 0.;
        assert!(visible, "{case} 保护区被整块藏掉了：{fit:?}");
    }

    #[test]
    fn rule_bar_fits_every_viewport_and_language() {
        for (frame_w, inner) in viewports() {
            for en in [false, true] {
                for tags in [0, 1, 3] {
                    for empty in [false, true] {
                        // 「没保护区」与「未设置说明」必须二选一，否则不是真实状态。
                        if empty == (tags > 0) {
                            continue;
                        }
                        let w = widths(inner, en, tags, empty);
                        let fit = w.fit();
                        check(
                            &w,
                            &fit,
                            &format!("{frame_w} en={en} tags={tags} empty={empty}"),
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn labels_yield_before_the_protected_dir() {
        // 1024 中文：一行排得下，标题与全路径标签都在。
        let (_, inner) = viewports()[0];
        let w = widths(inner, false, 1, false);
        let fit = w.fit();
        assert!(
            fit.label && fit.caption && !fit.short && !fit.stack,
            "{fit:?}"
        );

        // 1024 英文：标题让位、标签收成目录名，但仍在一行里。
        let w = widths(inner, true, 1, false);
        let fit = w.fit();
        assert!(!fit.label && !fit.caption && fit.short, "{fit:?}");
        assert!(!fit.stack, "一个保护区不该逼出两行：{fit:?}");

        // 1024 英文 + 三个保护区：换成两行（第二行很空，标签仍给全路径）。
        let w = widths(inner, true, 3, false);
        let fit = w.fit();
        assert!(fit.stack, "{fit:?}");
        assert!(!fit.short, "{fit:?}");
        assert!(w.row_w(false, false, true, false) > inner, "单行确实放不下");
    }
}
