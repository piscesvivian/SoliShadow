//! 底部执行条：统计块 + 改判槽位 + 保留 / 执行 / 撤销删除。
//!
//! 组件库的 `StatusBar` 给外框，应用只往里填内容；数字来自 `services::verdict`。

use gpui_kit::component::button::Button;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::status_bar::StatusBar;
use gpui_kit::component::{Disableable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::tokens::tokens;
use super::clickable;
use crate::i18n::t as tr;
use crate::services::verdict::Verdict;
use crate::state::{AppState, human};

/// 执行条定高（原型 56 px）。
const BAR_H: f32 = 56.;

impl AppState {
    pub(crate) fn render_action_bar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let v = Verdict::of(
            self.groups.iter().map(|g| g.files.len()),
            self.delete_paths().len(),
            self.pending_bytes(),
        );
        let overrides = self.count_overrides();
        let stale = self.is_stale();
        let undo_delete = self.last_deleted.is_some();

        // 执行条 = 组件库的 `StatusBar`：左/中/右三段、上边框、底色与文字色都归组件，
        // 应用只负责往里填内容。
        let mut bar = StatusBar::new()
            .w_full()
            .h(px(BAR_H))
            .px_4()
            .gap_3()
            // 统计块定宽：数字从 18 变 180 时不能推动右侧按钮。
            .left(
                h_flex()
                    .gap_3()
                    .items_center()
                    .child(stat(cx, "stat-groups", "组", v.groups.to_string()))
                    .child(stat(cx, "stat-delete", "待删", v.delete.to_string()))
                    .child(stat(cx, "stat-keep", "保留", v.keep.to_string()))
                    .child(stat(cx, "stat-freed", "可释放", human(v.bytes))),
            )
            // 中区 = 改判槽位：固定 178 px，有改判时可点「恢复规则结果」。
            .child(
                div()
                    .id("bar-last-action")
                    .w(px(178.))
                    .flex_shrink_0()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .test_support()
                    .when(overrides > 0, |el| {
                        el.text_color(t.primary)
                            .hover(|s| s.bg(t.muted))
                            .on_click(cx.listener(|this, _, _, cx| this.restore_rules(cx)))
                    })
                    .child(if overrides > 0 {
                        format!("! 手动改判 {overrides} 处 · 恢复规则结果")
                    } else {
                        tr("全部按规则判定").to_string()
                    }),
            )
            .right(clickable(
                "bar-keep-all",
                Button::new("keep-all")
                    .label(tr("全部保留"))
                    .on_click(cx.listener(|this, _, _, cx| this.keep_all(cx))),
            ))
            .right(clickable(
                "bar-execute",
                Button::new("execute")
                    .label(format!("移入回收站 · {}", v.delete))
                    .danger()
                    .disabled(stale || v.delete == 0)
                    .tooltip(if stale {
                        "结果已过期：改配置后必须重新扫描".to_string()
                    } else if v.delete == 0 {
                        "没有待删文件".to_string()
                    } else {
                        "先 dry-run 确认，再移入回收站".to_string()
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        // 不直接删：先弹 dry-run 确认层，确认后才执行。
                        this.confirm_execute = true;
                        cx.notify();
                    })),
            ));
        if undo_delete {
            bar = bar.right(clickable(
                "bar-undo-delete",
                Button::new("undo-delete")
                    .label(tr("撤销删除"))
                    .on_click(cx.listener(|this, _, _, cx| this.undo_delete(cx))),
            ));
        }

        div()
            .id("action-bar")
            .w_full()
            .flex_shrink_0()
            .test_support()
            .child(bar)
            .into_any_element()
    }
}

/// 执行条的单个统计块：标签在上、数值在下，宽度由父级定宽控制。
///
/// 整个块带一个稳定的 id 和 `aria_label`（"组 12"）：driver 验收时按 id 读标签，
/// 既不用截屏比对像素，也顺带给屏幕阅读器一个可念的名字。
fn stat(cx: &mut Context<AppState>, id: &'static str, label: &'static str, value: String) -> AnyElement {
    let t = tokens(cx);
    v_flex()
        .flex_shrink_0()
        .w(px(88.))
        .gap_0p5()
        .id(id)
        .aria_label(format!("{} {}", tr(label), value))
        .test_support()
        .child(
            div()
                .text_xs()
                .text_color(t.muted_foreground)
                .child(tr(label)),
        )
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(value),
        )
        .into_any_element()
}
