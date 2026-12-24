//! 结果页的两条提示：配置过期条与中止诊断条（"为什么是空的"闸门清单）。

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::i18n::t as tr;
use crate::i18n::tf;
use crate::state::*;

use super::util::{cfg_label, num};

impl AppState {
    pub(super) fn render_stale_bar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let old = self
            .scan_snapshot
            .map(|s| cfg_label(&s))
            .unwrap_or_else(|| "—".to_string());
        let now = cfg_label(&self.snapshot());
        NoticeBar::new("stale-bar", tr("配置已改，下面是旧配置的结果"))
            .icon("!")
            .sub(tr("改配置必须重扫：否则你看到的组和实际规则不是一回事。"))
            .row(
                div()
                    .text_xs()
                    .text_color(tokens(cx).muted_foreground)
                    .child(tf("旧结果基于「{}」，当前配置「{}」", &[&old, &now])),
            )
            .action(clickable(
                "stale-restore",
                Button::new("stale-restore-btn")
                    .label(tr("还原配置"))
                    .on_click(cx.listener(|this, _, _, cx| this.restore_config(cx))),
            ))
            .action(clickable(
                "stale-rescan",
                Button::new("stale-rescan-btn")
                    .label(tr("重新扫描"))
                    .primary()
                    .on_click(cx.listener(|this, _, _, cx| this.start_scan(cx))),
            ))
            .into_any_element()
    }

    pub(super) fn render_abort_bar(
        &mut self,
        info: crate::state::AbortInfo,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = tokens(cx);
        let stage = info
            .stage
            .map(|s| tr(s.label()).to_string())
            .unwrap_or_else(|| "—".to_string());
        let title = if info.groups == 0 {
            tr("已中止 · 还没有结果").to_string()
        } else {
            tf("已中止 · 只确认了 {} 组", &[&info.groups])
        };
        let mut bar = NoticeBar::new("abort-bar", title)
            .tone(NoticeTone::Neutral)
            .action(
                Button::new("abort-continue")
                    .label(tr("继续扫描"))
                    .on_click(cx.listener(|this, _, _, cx| this.continue_scan(cx))),
            )
            .action(
                Button::new("abort-gates")
                    .label(tr("为什么是空的？"))
                    .ghost()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.results.show_gates = !this.results.show_gates;
                        cx.notify();
                    })),
            )
            .action(Button::new("abort-export").label(tr("导出已有结果")).ghost().on_click(
                cx.listener(|this, _, window, cx| this.export_csv(window, cx)),
            ))
            .row(
                div()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child(tr("剩下的不是没有重复，而是还没轮到")),
            )
            .row(
                h_flex()
                    .gap_4()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child(tf("停下时阶段：{}", &[&stage]))
                    .child(tf(
                        "已读 {} / 总 {}",
                        &[&human(info.read), &human(info.total)],
                    ))
                    .child(tf("队列里还有 {} 组", &[&info.groups])),
            );
        if self.results.show_gates {
            let st = self.stats;
            let gates = [
                (
                    st.skipped_small,
                    tf("小于 {} 的文件", &[&human(self.min_size)]),
                    tr("已按设置跳过"),
                ),
                (
                    st.skipped_nonimage,
                    tr("非图片类型").to_string(),
                    if self.images_only {
                        tr("已按「仅图片」过滤")
                    } else {
                        tr("未开启「仅图片」")
                    },
                ),
                (
                    st.unique,
                    tr("同尺寸无对手").to_string(),
                    tr("已排除（不可能重复）"),
                ),
                (st.read_errors, tr("读取失败").to_string(), tr("已记入事件")),
                (
                    0,
                    tr("字节不同但视觉相同").to_string(),
                    tr("只有相似图能发现（v1.1）"),
                ),
            ];
            let mut list = v_flex().gap_1().pt_2();
            for (n, label, why) in gates {
                list = list.child(
                    h_flex()
                        .gap_3()
                        .text_xs()
                        .child(div().w(px(96.)).child(num(n)))
                        .child(div().w(px(180.)).child(label))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_color(t.muted_foreground)
                                .child(why),
                        ),
                );
            }
            bar = bar.row(list);
        }
        bar.into_any_element()
    }
}
