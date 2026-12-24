//! 执行前的 dry-run 确认层：把"要删多少、留多少、能省多少"先摊开给用户看。
//!
//! 数字与路径样本由 `services::verdict` 给，这里只负责排版；确认才动文件。

use gpui_kit::component::button::Button;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::tokens::tokens;
use super::{KvRow, clickable};
use crate::i18n::t as tr;
use crate::i18n::tf;
use crate::services::verdict::{sample, Verdict};
use crate::state::{AppState, human};

impl AppState {
    pub(super) fn render_confirm(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let all = self.delete_paths();
        let v = Verdict::of(
            self.groups.iter().map(|g| g.files.len()),
            all.len(),
            self.pending_bytes(),
        );
        let (sample, rest) = sample(&all, 6);

        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui::rgba(0x00000099))
            .child(
                v_flex()
                    .w(px(420.))
                    .gap_3()
                    .p_5()
                    .rounded(px(10.))
                    .bg(t.surface)
                    .border_1()
                    .border_color(t.border_strong)
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr("执行前确认")),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(t.muted_foreground)
                            .child(tr("下面是这次要执行的结果，确认后才会动文件。")),
                    )
                    .child(
                        v_flex()
                            .gap_1()
                            .p_3()
                            .rounded(px(8.))
                            .bg(t.muted)
                            .child(KvRow::new(
                                "移入回收站",
                                tf("{} 个文件", &[&v.delete]),
                            ))
                            .child(KvRow::new(
                                "保留",
                                tf("{} 个文件", &[&v.keep]),
                            ))
                            .child(KvRow::new("可释放", human(v.bytes)))
                            .child(KvRow::new(
                                "保护区不动",
                                tf("{} 个", &[&self.protected.len()]),
                            ))
                            .children(sample.into_iter().map(|p| {
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_xs()
                                    .text_color(t.muted_foreground)
                                    .child(p)
                            }))
                            .when(rest > 0, |el| {
                                el.child(
                                    div()
                                        .text_xs()
                                        .text_color(t.muted_foreground)
                                        .child(tf("还有 {} 个文件…", &[&rest])),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(t.muted_foreground)
                            .child(tr("删除是移入回收站，可以还原；不会永久删除。")),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .justify_end()
                            .child(clickable(
                                "confirm-cancel",
                                Button::new("confirm-cancel-btn")
                                    .label(tr("取消"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_execute = false;
                                        cx.notify();
                                    })),
                            ))
                            .child(clickable(
                                "confirm-ok",
                                Button::new("confirm-ok-btn")
                                    .label(tf("确认移入回收站 · {}", &[&v.delete]))
                                    .primary()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_execute = false;
                                        this.execute(cx);
                                    })),
                            )),
                    ),
            )
            .into_any_element()
    }

    /// 「清理缓存…」的确认层：清索引不可逆，先把"删多少、影响谁"说清楚再动手。
    pub(super) fn render_confirm_clear_index(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let entries = self.index_stat.entries;
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui::rgba(0x00000099))
            .child(
                v_flex()
                    .id("confirm-clear-index")
                    .test_support()
                    .w(px(420.))
                    .gap_3()
                    .p_5()
                    .rounded(px(10.))
                    .bg(t.surface)
                    .border_1()
                    .border_color(t.border_strong)
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr("清理索引缓存？")),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(t.muted_foreground)
                            .child(tf(
                                "这会删掉本机索引文件里的 {} 条记录；原文件与已有扫描结果都不受影响，下次扫描重新计算。",
                                &[&entries],
                            )),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .justify_end()
                            .child(clickable(
                                "clear-index-cancel",
                                Button::new("clear-index-cancel-btn")
                                    .label(tr("取消"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_clear_index = false;
                                        cx.notify();
                                    })),
                            ))
                            .child(clickable(
                                "clear-index-ok",
                                Button::new("clear-index-ok-btn")
                                    .label(tr("确认清理"))
                                    .primary()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_clear_index = false;
                                        this.clear_index(cx);
                                    })),
                            )),
                    ),
            )
            .into_any_element()
    }
}
