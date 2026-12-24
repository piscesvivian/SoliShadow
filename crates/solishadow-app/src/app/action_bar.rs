//! 底部执行条：统计块 + 改判槽位 + 保留 / 执行 / 撤销删除。
//!
//! 版式照原型 `.actionbar`：56 高、左右 16、上边框、`--surface` 底；
//! 左侧统计（保留绿 / 待删红 13 号半粗、可释放 12 号淡色），中间固定 178 px
//! 的改判槽位，右侧快捷键提示 + 两个按钮。槽位定宽是为了改判出现/消失时
//! 不推动右侧按钮。
//!
//! 宽度不够时**按优先级让位**，而不是把整排硬挤出边界（英文标签比中文长一截，
//! 1024 宽窗口尤其明显）：快捷键提示 → 无改判时的灰字占位 → 「组」→「可释放」。
//! 取舍依据是当前文案的实测宽度（[`text_w`]），数字从 18 变 180 也照样算得准；
//! 统计块、槽位、提示都可以收缩，右侧动作按钮永不收缩 —— 宁可少一条次要统计，
//! 也不能让按钮被裁掉半截。

use gpui_kit::component::button::Button;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::{Disableable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::NAV_W;
use super::tokens::{text_w, tokens};
use crate::app::design::{control, fs};
use crate::i18n::t as tr;
use crate::i18n::tf;
use crate::services::verdict::Verdict;
use crate::state::{AppState, human};

/// 执行条定高（原型 56 px）。
const BAR_H: f32 = 56.;
/// 统计块定宽槽位（原型 `.ab-summary` 的 336 px）。
const SUMMARY_W: f32 = 336.;
/// 改判槽位定宽（原型 `.ab-ovs` 的 178 px）。
const OVS_W: f32 = 178.;
/// 左右内边距（px_4）与块间距（gap_3）。
const PAD_X: f32 = 16.;
const GAP: f32 = 12.;
/// 统计块内部间距（gap_3）与标签/数字之间（gap_1）。
const STAT_GAP: f32 = 12.;
const STAT_INNER_GAP: f32 = 4.;
/// 每个统计块的兜底余量：标签与数字是两个文本节点，各自向上取整，
/// 排版宽度会比实测窄 1–2 px；不留这点余量，最后一个数字仍会被切掉半个字。
const STAT_SLACK: f32 = 2.;
/// 按钮文案之外的余量（左右内边距 10+10、边框 1+1，再加几像素兜底）。
/// 宁可早一点让统计让位，也不能让按钮顶出执行条。
const BTN_CHROME: f32 = 34.;
/// 键盘提示在最宽时才出现（原型只在宽窗口展示这一排快捷键）。
const HINT_MIN_W: f32 = 1180.;

impl AppState {
    pub(crate) fn render_action_bar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = tokens(cx);
        let v = Verdict::of(
            self.groups.iter().map(|g| g.files.len()),
            self.delete_paths().len(),
            self.pending_bytes(),
        );
        let overrides = self.count_overrides();
        let stale = self.is_stale();
        let undo_delete = self.last_deleted.is_some();
        let keep_label = tr("全部保留");
        let undo_label = tr("撤销删除");
        let exec_label = tf("移入回收站 · {}", &[&v.delete]);

        // 执行条铺满页面列：可用宽度 = 窗口宽 - 导航 - 左右内边距。
        let widths = BarWidths {
            inner: (self.frame.0 - NAV_W - PAD_X * 2.).max(0.),
            right: {
                let mut w = btn_w(window, &keep_label);
                if undo_delete {
                    w += GAP + btn_w(window, &undo_label);
                }
                w + GAP + btn_w(window, &exec_label)
            },
            groups: stat_w(window, "组", &v.groups.to_string(), fs::XS),
            keep: stat_w(window, "保留", &v.keep.to_string(), fs::MD),
            delete: stat_w(window, "待删", &v.delete.to_string(), fs::MD),
            freed: stat_w(window, "可释放", &human(v.bytes), fs::SM),
            hint: hint_w(window),
        };
        let fit = widths.fit(overrides > 0, self.frame.0 >= HINT_MIN_W);

        let mut bar = h_flex()
            .id("action-bar")
            .test_support()
            .w_full()
            .h(px(BAR_H))
            .flex_shrink_0()
            .overflow_hidden()
            .px(px(PAD_X))
            .gap(px(GAP))
            .items_center()
            .border_t_1()
            .border_color(t.border)
            .bg(t.surface)
            // 统计块：满档时保持原型定宽（数字从 18 变 180 也不推动右侧），
            // 开始让位后才跟着内容收短。
            .child(
                h_flex()
                    .id("bar-summary")
                    .w(px(fit.summary_w))
                    .flex_shrink_1()
                    .min_w_0()
                    .overflow_hidden()
                    .gap(px(STAT_GAP))
                    .items_baseline()
                    .test_support()
                    .when(fit.groups, |el| {
                        el.child(stat(
                            "stat-groups",
                            "组",
                            v.groups.to_string(),
                            t.faint,
                            fs::XS,
                        ))
                    })
                    .child(stat("stat-keep", "保留", v.keep.to_string(), t.success, fs::MD))
                    .child(stat("stat-delete", "待删", v.delete.to_string(), t.danger, fs::MD))
                    .when(fit.freed, |el| {
                        el.child(stat(
                            "stat-freed",
                            "可释放",
                            human(v.bytes),
                            t.faint,
                            fs::SM,
                        ))
                    }),
            )
            // 中区 = 改判槽位：固定 178 px，有改判时给一个可点的琥珀药丸。
            // 无改判且空间紧张时整个槽位让位（只是一句灰字，不值得挤掉统计）。
            .when(fit.ovs, |el| {
                el.child(
                    div()
                        .id("bar-last-action")
                        .w(px(OVS_W))
                        .flex_shrink_1()
                        .min_w_0()
                        .h(px(28.))
                        .flex()
                        .items_center()
                        .test_support()
                        .when(overrides > 0, |el| {
                            el.child(
                                h_flex()
                                    .id("bar-override-pill")
                                    .h(px(24.))
                                    .max_w_full()
                                    .min_w_0()
                                    .pl(px(5.))
                                    .pr(px(9.))
                                    .gap(px(6.))
                                    .items_center()
                                    .rounded(px(12.))
                                    .border_1()
                                    .border_color(t.warn.opacity(0.45))
                                    .bg(t.warn.opacity(0.13))
                                    .text_size(px(fs::SM))
                                    .text_color(t.foreground)
                                    .hover(|s| s.border_color(t.warn))
                                    .on_click(cx.listener(|this, _, _, cx| this.restore_rules(cx)))
                                    .child(
                                        div()
                                            .size(px(14.))
                                            .flex_shrink_0()
                                            .rounded_full()
                                            .bg(t.warn)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(10.))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(gpui::rgb(0x1a1206))
                                            .child("!"),
                                    )
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .child(tf("手动改判 {} 处", &[&overrides])),
                                    ),
                            )
                        })
                        .when(overrides == 0, |el| {
                            el.child(
                                div()
                                    .text_size(px(fs::SM))
                                    .text_color(t.faint)
                                    .child(tr("全部按规则判定")),
                            )
                        }),
                )
            })
            .child(div().flex_1().min_w_0())
            .when(fit.hint, |el| {
                el.child(
                    h_flex()
                        .flex_shrink_1()
                        .min_w_0()
                        .overflow_hidden()
                        .gap_1()
                        .items_center()
                        .text_size(px(fs::SM))
                        .text_color(t.faint)
                        .child(kbd(cx, "J"))
                        .child(kbd(cx, "K"))
                        .child(div().child(tr("切换组 ·")))
                        .child(kbd(cx, "X"))
                        .child(div().child(tr("标记删除"))),
                )
            })
            .child(action_slot(
                "bar-keep-all",
                Button::new("keep-all")
                    .label(keep_label)
                    .on_click(cx.listener(|this, _, _, cx| this.keep_all(cx))),
            ));

        if undo_delete {
            bar = bar.child(action_slot(
                "bar-undo-delete",
                Button::new("undo-delete")
                    .label(undo_label)
                    .on_click(cx.listener(|this, _, _, cx| this.undo_delete(cx))),
            ));
        }

        bar.child(action_slot(
            "bar-execute",
            Button::new("execute")
                .label(exec_label)
                .danger()
                .disabled(stale || v.delete == 0)
                .tooltip(if stale {
                    tr("结果已过期：改配置后必须重新扫描").to_string()
                } else if v.delete == 0 {
                    tr("没有待删文件").to_string()
                } else {
                    tr("先 dry-run 确认，再移入回收站").to_string()
                })
                .on_click(cx.listener(|this, _, _, cx| {
                    // 不直接删：先弹 dry-run 确认层，确认后才执行。
                    this.confirm_execute = true;
                    cx.notify();
                })),
        ))
        .into_any_element()
    }
}

/// 执行条各段的**实测**宽度（DIP）。
///
/// 实测而不是估字数：中/英文与不同字号（11 / 12 / 13）差得很远，
/// 数字从 43 变 12,470 也会把按钮撑宽，只有实测才对得上真实排版。
struct BarWidths {
    /// 左右内边距之间的可用宽度。
    inner: f32,
    /// 右侧动作按钮占宽（含彼此间距）。
    right: f32,
    groups: f32,
    keep: f32,
    delete: f32,
    freed: f32,
    /// 快捷键提示占宽。
    hint: f32,
}

/// 放得下的那些块。
#[derive(Clone, Copy, Debug)]
struct BarFit {
    hint: bool,
    groups: bool,
    freed: bool,
    /// 改判槽位是否占位（有改判时必占，改判痕迹必须可见）。
    ovs: bool,
    /// 统计块实际宽度。
    summary_w: f32,
}

impl BarWidths {
    /// 当前这一档排下来要占多宽（不含左右内边距）。
    fn total(&self, fit: &BarFit) -> f32 {
        let mut total = fit.summary_w + GAP;
        if fit.ovs {
            total += GAP + OVS_W;
        }
        if fit.hint {
            total += GAP + self.hint;
        }
        total + GAP + self.right
    }

    /// 统计块宽度：满档保持原型定宽（数字变化不挪动右侧），让位后才收短。
    fn summary_w(&self, groups: bool, freed: bool) -> f32 {
        let mut content = self.keep + STAT_GAP + self.delete;
        if freed {
            content += STAT_GAP + self.freed;
        }
        if groups {
            content += STAT_GAP + self.groups;
        }
        if groups && freed {
            content.max(SUMMARY_W)
        } else {
            content
        }
    }

    /// 按优先级逐轮让位，直到整条排得下。
    ///
    /// 保留 / 待删是判定结论，永远留着；剩下的按「谁最不伤信息」往下砍：
    /// 快捷键提示（装饰）→ 灰字占位（没有改判时的说明）→「组」（列表头上也有）
    /// →「可释放」。
    fn fit(&self, overrides: bool, hint_allowed: bool) -> BarFit {
        let mut fit = BarFit {
            hint: hint_allowed,
            groups: true,
            freed: true,
            ovs: true,
            summary_w: 0.,
        };
        for _ in 0..5 {
            fit.summary_w = self.summary_w(fit.groups, fit.freed);
            if self.total(&fit) <= self.inner {
                return fit;
            }
            if fit.hint {
                fit.hint = false;
            } else if fit.ovs && !overrides {
                fit.ovs = false;
            } else if fit.groups {
                fit.groups = false;
            } else if fit.freed {
                fit.freed = false;
            } else {
                // 连两个主统计都排不下（极窄窗口）：留给 flex 收缩兜底。
                return fit;
            }
        }
        fit
    }
}

/// 右侧动作按钮的壳：带 id（driver 读几何），且**不参与收缩**。
fn action_slot(id: &'static str, el: impl IntoElement) -> AnyElement {
    div()
        .id(id)
        .test_support()
        .flex_shrink_0()
        .child(el)
        .into_any_element()
}

/// 单个统计块的宽度：标签 + 4 px + 数字（md 档数字是半粗）。
fn stat_w(window: &Window, label: &'static str, value: &str, font: f32) -> f32 {
    let weight = if font >= fs::MD {
        FontWeight::SEMIBOLD
    } else {
        FontWeight::NORMAL
    };
    text_w(window, &tr(label), font, FontWeight::NORMAL)
        + STAT_INNER_GAP
        + text_w(window, value, font, weight)
        + STAT_SLACK
}

/// 按钮宽度：文案（按钮 Medium 档）+ 内边距与边框的余量。
fn btn_w(window: &Window, label: &str) -> f32 {
    text_w(window, label, fs::MD, FontWeight::NORMAL) + BTN_CHROME
}

/// 快捷键提示的宽度：三个 18 px 键帽 + 两段文案 + 4 个 gap + 兜底余量。
fn hint_w(window: &Window) -> f32 {
    3. * control::KBD_H
        + 4. * 4.
        + text_w(window, &tr("切换组 ·"), fs::SM, FontWeight::NORMAL)
        + text_w(window, &tr("标记删除"), fs::SM, FontWeight::NORMAL)
        + 8.
}

/// 执行条统计：标签与数字同号、排成一行（原型 `.ab-keep` / `.ab-del` / `.ab-sub`）。
fn stat(
    id: &'static str,
    label: &'static str,
    value: String,
    color: Hsla,
    font: f32,
) -> AnyElement {
    h_flex()
        .flex_shrink_0()
        .gap_1()
        .items_baseline()
        .id(id)
        .aria_label(format!("{} {}", tr(label), value))
        .test_support()
        .child(
            div()
                .text_size(px(font))
                .text_color(color)
                .child(tr(label)),
        )
        .child(
            div()
                .text_size(px(font))
                .font_weight(if font >= fs::MD {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(color)
                .child(value),
        )
        .into_any_element()
}

/// 原型 `.kbd`：18 高、3 px 圆角、10 号等宽字、下边框加粗。
fn kbd(cx: &mut Context<AppState>, label: &'static str) -> AnyElement {
    let t = tokens(cx);
    h_flex()
        .flex_shrink_0()
        .h(px(control::KBD_H))
        .min_w(px(18.))
        .px(px(4.))
        .rounded(px(3.))
        .border_1()
        .border_color(t.border_strong)
        .bg(t.muted)
        .items_center()
        .justify_center()
        .text_size(px(control::KBD_FS))
        .text_color(t.muted_foreground)
        .child(label)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    // 只取用到的几项：`use super::*` 会把 `gpui::test` 一起带进来，
    // 把内建的 `#[test]` 盖掉（属性宏展开成异步用例，直接撞递归上限）。
    use super::{BarFit, BarWidths, GAP, HINT_MIN_W, PAD_X, STAT_GAP};
    use crate::app::NAV_W;

    /// 三档要验收的窗口尺寸（与验收口径一致）与执行条可用宽度。
    fn viewports() -> Vec<(f32, f32)> {
        [1024., 1280., 1440.]
            .into_iter()
            .map(|w| (w, w - NAV_W - PAD_X * 2.))
            .collect()
    }

    /// 实测宽度快照（引擎实测 + 兜底余量，取自 1024/1280 两种语言的实际排版）。
    fn widths(inner: f32, en: bool, undo: bool, long_count: bool) -> BarWidths {
        let (groups, keep, delete, freed, hint) = if en {
            (57.2, 50.8, 80.3, 119.2, 229.2)
        } else {
            (29.2, 49.2, 49.2, 87.2, 174.2)
        };
        // 按钮：文案 + 内边距余量；「Undo deletion / 撤销删除」只在删过文件后出现。
        let (keep_btn, undo_btn, exec_btn) = if en {
            (82.8, 122., 130.6)
        } else {
            (86., 90., 131.)
        };
        let exec = if long_count { exec_btn + 14. } else { exec_btn };
        let mut right = keep_btn;
        if undo {
            right += GAP + undo_btn;
        }
        right += GAP + exec;
        BarWidths {
            inner,
            right,
            groups,
            keep,
            delete,
            freed,
            hint,
        }
    }

    /// 一条排得下的判定：总宽不超可用宽度，且两个主统计没被挤掉。
    fn check(w: &BarWidths, fit: &BarFit, case: &str) {
        let total = w.total(fit);
        assert!(
            total <= w.inner + 0.01,
            "{case} 排不下：total={total} inner={} fit={fit:?}",
            w.inner
        );
        let primary = w.keep + STAT_GAP + w.delete;
        assert!(
            fit.summary_w >= primary - 0.01,
            "{case} 主统计被挤掉：fit={fit:?}"
        );
    }

    #[test]
    fn bar_fits_every_viewport_and_state() {
        for (frame_w, inner) in viewports() {
            for en in [false, true] {
                for undo in [false, true] {
                    for long_count in [false, true] {
                        for overrides in [false, true] {
                            let w = widths(inner, en, undo, long_count);
                            let fit = w.fit(overrides, frame_w >= HINT_MIN_W);
                            let case =
                                format!("{frame_w} en={en} undo={undo} long={long_count} ovs={overrides}");
                            check(&w, &fit, &case);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn secondary_stats_yield_before_primary_ones() {
        // 1024 英文默认态：四块都在，统计块按内容放宽到 336 以上，数字不被切。
        let (_, inner) = viewports()[0];
        let w = widths(inner, true, false, false);
        let fit = w.fit(false, false);
        assert!(fit.groups && fit.freed && fit.ovs && !fit.hint, "{fit:?}");
        assert!(fit.summary_w >= 336., "{fit:?}");

        // 1024 英文 + 删过文件 + 有改判：先让「组」和「可释放」，改判药丸留着。
        let w = widths(inner, true, true, false);
        let fit = w.fit(true, false);
        assert!(!fit.groups && !fit.freed, "{fit:?}");
        assert!(fit.ovs, "有改判时槽位必须留着：{fit:?}");

        // 1280 默认态：宽窗口才展示那排快捷键提示。
        let (_, inner) = viewports()[1];
        let w = widths(inner, false, false, false);
        assert!(w.fit(false, true).hint);
    }

    #[test]
    fn overrides_slot_survives_long_labels() {
        let (_, inner) = viewports()[0];
        let w = widths(inner, true, true, true);
        let fit = w.fit(true, false);
        assert!(fit.ovs, "改判痕迹必须可见：{fit:?}");
        assert!(w.total(&fit) <= inner + 0.01);
    }
}
