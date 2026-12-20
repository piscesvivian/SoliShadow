//! results 页。布局几何统一来自 `ui::layout::Layout`，这里只写内容。

use super::*;
use gpui_kit::base::v_virtual_list;

impl AppState {
    pub(crate) fn render_results(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);

        if self.groups.is_empty() {
            return v_flex()
                .size_full()
                .min_h_0()
                .min_w_0()
                .child(self.page_head(cx, self.banner.clone()))
                .child(
                    v_flex()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .child(div().text_sm().child(tr("还没有结果")))
                        .child(
                            div()
                                .text_xs()
                                .text_color(t.muted_foreground)
                                .child(tr("去「扫描设置」选好位置后开扫；扫描过程中也能切回来看")),
                        ),
                )
                .into_any_element();
        }

        let count = self.groups.len();
        // 组列表是虚拟列表（组件库的 v_virtual_list），10 万组也只渲染视口内的行。
        // 行高固定 60，尺寸表按组数缓存，不每帧重建。
        self.ensure_row_sizes();
        let sizes = self.rows_size.clone();
        let list = v_virtual_list(cx.entity(), "groups", sizes, |this: &mut AppState, range, _w, cx| {
            range
                .map(|ix| this.render_group_row(ix, cx).into_any_element())
                .collect::<Vec<_>>()
        })
        .flex_1()
        .min_h_0();

        // 显式算像素，不用 flex 分摊：GPUI 里长路径会把 flex 子项撑到 min-content，
        // 结果预览列和底部执行条直接被挤出窗口。
        //
        // 宽度还得跟屏幕走：这台机是 1920×1080 @200%，逻辑只有 960×540，
        // 三栏按 308/372 硬排必然溢出，所以按阈值收窄。
        // 几何只问 Layout 要，页里不再做加减法。
        let l = Layout::with_nav(self.frame.0, self.frame.1, self.nav_w());

        // 三栏用组件库的 ResizablePanelGroup：分隔线、光标、拖拽、最小/最大宽度都是它的职责。
        // 组件默认每个面板 `flex_grow_1`，中列内容（长路径）又会把 basis 撑成 min-content，
        // 结果预览列被中列挤没。所以：左右两栏 `.fixed()` 守自己的宽度，中列 basis 归零、吃剩余。
        let mut cols = h_resizable("results-cols")
            .child(
                resizable_panel()
                    .size(px(l.list_w))
                    .size_range(px(220.)..px(560.))
                    .fixed()
                    .child(div().size_full().min_h_0().min_w_0().child(list)),
            )
            .child(
                resizable_panel()
                    .size(px(l.detail_w))
                    .size_range(px(260.)..px(1600.))
                    .fixed()
                    .child(
                        div()
                            .size_full()
                            .min_w_0()
                            .overflow_hidden()
                            .child(self.render_group_detail(cx)),
                    ),
            );
        if l.preview_w > 0. {
            cols = cols.child(
                resizable_panel()
                    .size(px(l.preview_w))
                    .size_range(px(280.)..px(560.))
                    .fixed()
                    .child(
                        div()
                            .size_full()
                            .min_w_0()
                            .overflow_hidden()
                            .child(self.render_preview(cx)),
                    ),
            );
        }
        let body = div()
            .h(px(l.results_h))
            .flex_shrink_0()
            .min_h_0()
            .w_full()
            .min_w_0()
            .overflow_hidden()
            .child(cols);

        v_flex()
            .size_full()
            .min_h_0()
            .min_w_0()
            .bg(t.background)
            .text_color(t.foreground)
            .child(self.page_head(cx, self.banner.clone()))
            .child(self.render_rule_bar(cx))
            .child(self.render_sort_row(cx))
            .child(body)
            // 执行条是本页最后一项：页面高度由常量决定（104+43+36+正文+56 = 窗口高），
            // 不再依赖父级 flex 分配，也就不会被别处的 min-content 顶出窗口。
            .child(self.render_action_bar(cx))
            .into_any_element()
    }

    fn render_group_row(&self, ix: usize, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let selected = ix == self.selected;
        let Some(g) = self.groups.get(ix) else {
            return div().into_any_element();
        };
        let keep_n = g.files.iter().filter(|f| self.is_kept(&f.path)).count();
        let delete_n = g.files.len() - keep_n;
        let bg = if selected { t.muted } else { t.background };

        h_flex()
            .id(("group", ix))
            .h(px(60.))
            .min_h_0()
            .items_center()
            .overflow_hidden()
            .px_3()
            .py_2()
            .gap_2()
            .bg(bg)
            .border_b_1()
            .border_color(t.border)
            .hover(|s| s.bg(t.muted))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.selected = ix;
                this.focus_file = 0;
                cx.notify();
            }))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .child(
                        div()
                            .text_sm()
                            .child(format!("{} ×{}", human(g.size), g.files.len())),
                    )
                    .child(div().text_xs().text_color(t.muted_foreground).child(format!(
                        "省 {} · 删 {}",
                        human(g.wasted()),
                        delete_n
                    ))),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child(format!("#{}", ix + 1)),
            )
            .when(g.provisional, |el| {
                el.child(
                    div()
                        .px_1p5()
                        .py_0p5()
                        .rounded(px(4.))
                        .bg(t.muted)
                        .text_xs()
                        .child(tr("候选")),
                )
            })
            .into_any_element()
    }

    fn render_group_detail(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);        let Some(g) = self.groups.get(self.selected) else {
            return div().into_any_element();
        };
        let group_ix = self.selected;
        let size = g.size;
        let hash = g.hash;
        let files: Vec<_> = g.files.clone();

        // 列宽只有 200 多 DIP 时，把按钮放在标题右侧会把标题挤成两行，看着像排版坏了。
        // 所以标题独占两行（截断），按钮落到下一行，宽度怎么变都不会抖。
        let header = v_flex()
            .gap_2()
            .pb_3()
            .border_b_1()
            .border_color(t.border)
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .child(format!("{} 个文件 · 每个 {}", files.len(), human(size))),
            )
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child(format!("BLAKE3 {}", short_hash(&hash))),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("open-compare")
                            .label(tr("对比"))
                            .on_click(cx.listener(|this, _, _, cx| this.open_compare(cx))),
                    )
                    .child(
                        Button::new("keep-group-rule")
                            .label(tr("整组按规则"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.keep_only(group_ix, 0, cx);
                            })),
                    ),
            );

        let mut rows = v_flex().gap_1().id("files").overflow_y_scroll();
        for (fi, f) in files.iter().enumerate() {
            let kept = self.is_kept(&f.path);
            let path = f.path.clone();
            let focus = fi == self.focus_file;
            let row_bg = if focus { t.muted } else { t.background };
            let dir = f.dir.clone();
            let protect_dir = f.path.parent().map(|p| p.to_path_buf());
            let protected = protect_dir
                .as_ref()
                .map(|d| self.protected.contains(d))
                .unwrap_or(false);

            rows = rows.child(
                h_flex()
                    .id(("file", fi))
                    .w_full()
                    .min_w_0()
                    .overflow_hidden()
                    .gap_3()
                    .px_2()
                    .py_2()
                    .rounded(px(8.))
                    .bg(row_bg)
                    .hover(|s| s.bg(t.muted))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.focus_file = fi;
                        cx.notify();
                    }))
                    .child(
                        Checkbox::new(("keep", fi))
                            .checked(kept)
                            .on_click(cx.listener(move |this, _checked: &bool, _, cx| {
                                this.toggle_keep(path.clone(), cx);
                            })),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_0p5()
                            .child(
                                div()
                                    .min_w_0()
                                    .text_sm()
                                    .truncate()
                                    .when(kept, |el| el.text_color(t.foreground))
                                    .child(f.name.clone()),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .text_xs()
                                    .truncate()
                                    .text_color(t.muted_foreground)
                                    .child(dir.clone()),
                            ),
                    )
                    .when(protected, |el| {
                        el.child(
                            div()
                                .px_1p5()
                                .py_0p5()
                                .rounded(px(4.))
                                .bg(t.muted)
                                .text_xs()
                                .child(tr("保护区")),
                        )
                    })
                    .child(
                        div()
                            .text_xs()
                            .text_color(if kept { t.primary } else { t.danger })
                            .child(if kept { "保留" } else { "删除" }),
                    ),
            );
        }

        v_flex()
            .h_full()
            .w_full()
            .flex_shrink_0()
            .min_w_0()
            .overflow_hidden()
            .p_4()
            .gap_3()
            .child(header)
            .child(div().flex_1().min_h_0().w_full().child(rows))
            .into_any_element()
    }

    fn render_preview(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let focus = self.focus_path();
        let group_ix = self.selected;
        let file_ix = self.focus_file;
        // 预览要的是"这张图多大、什么时候改的"，用来派生缩略图缓存键。
        let focus_row = self
            .selected_group()
            .and_then(|g| g.files.get(file_ix.min(g.files.len().saturating_sub(1))))
            .cloned();

        let mut pane = v_flex()
            .h_full()
            .w_full()
            .flex_shrink_0()
            .p_4()
            .gap_3()
            .border_l_1()
            .border_color(t.border)
            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(tr("预览")));

        // 预览框占满面板剩下的高度，图按 Contain 缩放进框；面板可拖，图跟着走，
        // 不再自己算 4:3 的像素（那种算法必须知道列宽，拖一下就错了）。
        let mut body = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .rounded(px(8.))
            .bg(t.muted)
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden();

        match focus {
            Some(f) if f.is_image => {
                // 走缩略图：320 px 就够铺满这块面板，省掉一次几千万像素的解码。
                if let Some(row) = focus_row.as_ref() {
                    self.ensure_thumb(&row.path, row.size, row.mtime, cx);
                }
                let src = self.image_for(&f.path);
                body = body.child(img(src).size_full().object_fit(ObjectFit::Contain));
            }
            _ => {
                body = body.child(
                    div()
                        .text_xs()
                        .text_color(t.muted_foreground)
                        .child(tr("没有可预览的图片")),
                );
            }
        }
        pane = pane.child(body);

        if let Some(g) = self.selected_group() {
            if let Some(file) = g.files.get(file_ix.min(g.files.len().saturating_sub(1))) {
                let dir = file.path.parent().map(|p| p.to_path_buf());
                let dir_label = file
                    .path
                    .parent()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_default();
                let protected = dir
                    .as_ref()
                    .map(|d| self.protected.contains(d))
                    .unwrap_or(false);
                pane = pane
                    .child(
                        v_flex()
                            .gap_1()
                            .child(div().text_sm().child(file.name.clone()))
                            .child(
                                div()
                                    .min_w_0()
                                    .text_xs()
                                    .truncate()
                                    .text_color(t.muted_foreground)
                                    .child(dir_label),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(t.muted_foreground)
                                    .child(format!("{} · BLAKE3 {}", human(file.size), short_hash(&g.hash))),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                Button::new("keep-this")
                                    .label(tr("只保留这张"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.keep_only(group_ix, file_ix, cx);
                                    })),
                            )
                            .child(
                                Button::new("protect-dir")
                                    .label(if protected { "取消保护此文件夹" } else { "保护此文件夹" })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(dir) = dir.clone() {
                                            this.protect_dir(dir, cx);
                                        }
                                    })),
                            ),
                    );
            }
        }

        pane.into_any_element()
    }

}