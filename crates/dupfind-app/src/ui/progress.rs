//! progress 页。布局几何统一来自 `ui::layout::Layout`，这里只写内容。

use super::*;

impl AppState {
    pub(crate) fn render_progress(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let stage_ix = self.stage.map(stage_index);

        let mut ledger = self.card(cx, "阶段");
        // 阶段进度用组件库的 Progress：四段阶梯整体占比，给"还要多久"一个直观刻度。
        let done = stage_ix.map(|i| i as f32 + 0.5).unwrap_or(0.);
        ledger = ledger.child(
            v_flex()
                .gap_2()
                .pb_2()
                .child(Progress::new("scan-progress").value(done / 4. * 100.))
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .text_xs()
                        .text_color(t.muted_foreground)
                        .child(format!("阶段 {}/4", stage_ix.map(|i| i + 1).unwrap_or(0)))
                        .child(div().w(px(8.)))
                        .child(match self.stage {
                            Some(s) => tr(s.label()),
                            None => tr("未开始"),
                        }),
                ),
        );
        for (ix, stage) in [
            Stage::Enumerate,
            Stage::Prefix,
            Stage::Full,
            Stage::Verify,
        ]
        .iter()
        .enumerate()
        {
            let state = match stage_ix {
                Some(cur) if cur == ix => ("进行中", t.primary),
                Some(cur) if cur > ix => ("完成", t.muted_foreground),
                _ => ("等待", t.muted_foreground),
            };
            ledger = ledger.child(
                h_flex()
                    .gap_3()
                    .child(
                        div()
                            .w(px(20.))
                            .text_xs()
                            .text_color(state.1)
                            .child(format!("{}", ix + 1)),
                    )
                    .child(div().w(px(90.)).text_sm().child(tr(stage.label())))
                    .child(div().flex_1().text_xs().text_color(state.1).child(state.0))
                    .child(
                        div()
                            .text_xs()
                            .text_color(t.muted_foreground)
                            .child(if ix == 0 { self.stage_detail.clone() } else { String::new() }),
                    ),
            );
        }

        let mut numbers = self.card(cx, "这一轮的数字");
        numbers = numbers
            .child(kv(cx, "已扫文件", self.stats.files_seen.to_string()))
            .child(kv(cx, "候选（同尺寸≥2）", self.stats.candidates.to_string()))
            .child(kv(cx, "前缀相同", format!("{} 组", self.groups.len())))
            .child(kv(
                cx,
                "已读",
                human(self.stats.prefix_bytes + self.stats.full_bytes),
            ))
            .child(kv(cx, "读取失败", self.stats.read_errors.to_string()));

        let mut feed = v_flex().gap_1().id("feed").h_full().overflow_y_scroll();
        if self.feed.is_empty() {
            feed = feed.child(
                div()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child(if self.scanning {
                        "等待第一个候选文件…"
                    } else {
                        "还没有开扫"
                    }),
            );
        }
        for f in self.feed.iter().rev().take(120) {
            feed = feed.child(
                h_flex()
                    .gap_2()
                    .child(div().w(px(8.)).child(div().size(px(6.)).rounded_full().bg(t.primary)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .child(f.name.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(t.muted_foreground)
                            .child(human(f.size)),
                    ),
            );
        }

        let feed_card = self.card(cx, "文件流水").child(div().flex_1().min_h_0().child(feed));

        let actions = h_flex()
            .gap_2()
            .child(
                Button::new("stop-scan")
                    .label(if self.stopping { "正在停止…" } else { "停止并查看已有结果" })
                    .on_click(cx.listener(|this, _, _, cx| this.stop_scan(cx))),
            )
            .child(
                Button::new("peek-results")
                    .label(tr("边扫边看结果"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.page = Page::Results;
                        cx.notify();
                    })),
            );

        v_flex()
            .size_full()
            .min_h_0()
            .min_w_0()
            .child(self.page_head(cx, self.banner.clone()))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_start()
                    .gap_4()
                    .px_6()
                    .pb_6()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .gap_4()
                            .child(ledger)
                            .child(feed_card),
                    )
                    .child(
                        v_flex()
                            .w(px(320.))
                            .gap_4()
                            .child(numbers)
                            .child(actions),
                    ),
            )
            .into_any_element()
    }

    // ── 重复结果 ───────────────────────────────────────────────────────
}