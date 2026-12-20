//! setup 页。布局几何统一来自 `ui::layout::Layout`，这里只写内容。

use super::*;

impl AppState {
    pub(crate) fn render_setup(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let l = Layout::with_nav(self.frame.0, self.frame.1, self.nav_w());
        let chip = if self.roots.is_empty() {
            Some("还没有结果：选定位置与确认级别后开扫".to_string())
        } else {
            Some(format!(
                "{} 个位置 · 最小 {} · {}",
                self.roots.len(),
                human(self.min_size),
                tr(self.confirm.label())
            ))
        };

        let mut roots_card = self.card(cx, "扫描位置")
            .child(
                Button::new("pick-folder")
                    .label(tr("＋ 添加文件夹"))
                    .on_click(cx.listener(|this, _, _, cx| this.pick_folder(cx))),
            );

        if self.roots.is_empty() {
            roots_card = roots_card.child(
                div()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child(tr("可以加多个磁盘与移动硬盘，慢盘会自动降级为采样确认")),
            );
        }

        for (ix, root) in self.roots.iter().enumerate() {
            let name = root
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| root.to_string_lossy().to_string());
            let full = root.to_string_lossy().to_string();
            roots_card = roots_card.child(
                h_flex()
                    .gap_2()
                    .p_2()
                    .rounded(px(8.))
                    .bg(t.muted)
                    .child(v_flex().flex_1().min_w_0().child(div().text_sm().child(name)))
                    .child(
                        div()
                            .text_xs()
                            .text_color(t.muted_foreground)
                            .child(full),
                    )
                    .child(
                        Button::new(("rm-root", ix))
                            .label("×")
                            .on_click(cx.listener(move |this, _, _, cx| this.remove_root(ix, cx))),
                    ),
            );
        }

        let mut opts = self.card(cx, "比对选项");
        opts = opts.child(
            h_flex()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .text_color(t.muted_foreground)
                        .child(tr("最小文件")),
                )
                .children([64 * 1024u64, 1024 * 1024, 10 * 1024 * 1024].iter().map(|&n| {
                    let active = self.min_size == n;
                    Button::new(("minsize", n))
                        .label(human(n))
                        .when(active, |b| b.primary())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.min_size = n;
                            cx.notify();
                        }))
                })),
        );
        opts = opts.child(
            h_flex()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .text_color(t.muted_foreground)
                        .child(tr("确认级别")),
                )
                .children([Confirm::Sample, Confirm::Full, Confirm::Byte].iter().map(|&c| {
                    let active = self.confirm == c;
                    Button::new(("confirm", c as usize))
                        .label(tr(c.label()))
                        .when(active, |b| b.primary())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.confirm = c;
                            cx.notify();
                        }))
                })),
        );
        opts = opts.child(
            div()
                .text_xs()
                .text_color(t.muted_foreground)
                .child(
                    "全量确认只对前缀 64 KiB 撞上的文件再读一遍全文；\
                     采样确认对大于 64 KiB 的文件只看前缀。",
                ),
        );

        // 保护区：独立入口 + 列表。规则③「保护区不删」认的就是这里。
        let mut prot = self.card(cx, "保护区（永不删除）").child(
            Button::new("add-protect")
                .label(tr("＋ 添加保护文件夹"))
                .on_click(cx.listener(|this, _, _, cx| this.pick_protect_dir(cx))),
        );
        if self.protected.is_empty() {
            prot = prot.child(
                div()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child(tr("比如放证件、原片、归档的目录；组内命中保护区的文件不会被勾成待删")),
            );
        }
        let mut dirs: Vec<_> = self.protected.iter().cloned().collect();
        dirs.sort();
        for (ix, dir) in dirs.into_iter().enumerate() {
            let label = dir.to_string_lossy().to_string();
            let d = dir.clone();
            prot = prot.child(
                h_flex()
                    .gap_2()
                    .p_2()
                    .rounded(px(8.))
                    .bg(t.muted)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .child(label),
                    )
                    .child(
                        Button::new(("rm-protect", ix))
                            .label("×")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.protect_dir(d.clone(), cx);
                            })),
                    ),
            );
        }

        let mut right = self.card(cx, "外观与语言");
        right = right
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .w(px(56.))
                            .flex_shrink_0()
                            .text_xs()
                            .text_color(t.muted_foreground)
                            .child(tr("主题")),
                    )
                    .child({
                        let this = cx.entity();
                        TabBar::new("pref-theme")
                            .segmented()
                            .selected_index(if self.prefs.dark { 0 } else { 1 })
                            .child(Tab::new().label(tr("深色")))
                            .child(Tab::new().label(tr("浅色")))
                            .on_click(move |ix, _w, cx| {
                                this.update(cx, |s, cx| s.set_dark(*ix == 0, cx));
                            })
                    }),
            )
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .w(px(56.))
                            .flex_shrink_0()
                            .text_xs()
                            .text_color(t.muted_foreground)
                            .child(tr("语言")),
                    )
                    .child({
                        let this = cx.entity();
                        TabBar::new("pref-lang")
                            .segmented()
                            .selected_index(if self.prefs.en { 1 } else { 0 })
                            .child(Tab::new().label("中文"))
                            .child(Tab::new().label("English"))
                            .on_click(move |ix, _w, cx| {
                                this.update(cx, |s, cx| s.set_en(*ix == 1, cx));
                            })
                    }),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child(tr("偏好会保存到本机，下次启动沿用。")),
            );

        let mut est = self.card(cx, "预计开销");
        est = est
            .child(kv(cx, "位置数", self.roots.len().to_string()))
            .child(kv(cx, "最小文件", human(self.min_size)))
            .child(kv(cx, "确认级别", tr(self.confirm.label()).to_string()))
            .child(
                div()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child(tr("扫描不改动文件；任何删除都进回收站。")),
            )
            .child(
                Button::new("start-scan")
                    .primary()
                    .label(tr("开始扫描"))
                    .on_click(cx.listener(|this, _, _, cx| this.start_scan(cx))),
            );

        v_flex()
            .size_full()
            .min_h_0()
            .min_w_0()
            .child(self.page_head(cx, chip))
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
                            .w(px(l.main_w))
                            .flex_shrink_0()
                            .gap_4()
                            .child(roots_card)
                            .child(opts)
                            .child(prot),
                    )
                    .child(
                        v_flex()
                            .w(px(l.side_w))
                            .flex_shrink_0()
                            .gap_4()
                            .child(right)
                            .child(est),
                    ),
            )
            .into_any_element()
    }

    // ── 扫描进度 ───────────────────────────────────────────────────────
}