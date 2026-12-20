//! 界面：导航壳 + 四页 + 底部执行条。
//!
//! 结构与原型一致：左侧 WinUI 式图标导航（56 px），右侧是页头 + 内容。
//! 页头定高 104 px，卡片从同一条基线开始 —— 切页不跳，见设计文档 §4。

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::state::{human, AppState, CompareMode, GroupRow, Page, SortKey};
use dupfind_core::{Confirm, Stage};

const PAGE_HEAD: f32 = 104.;
const NAV_W: f32 = 56.;
const LIST_W: f32 = 308.;
const PREVIEW_W: f32 = 372.;
const BAR_H: f32 = 56.;
const RULE_BAR_H: f32 = 43.;

impl Render for AppState {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        // `Window::bounds()` 给的是**物理像素**，而 `px()` 是逻辑单位（DIP）。
        // 本机 200% 缩放，不除 scale 会把 1780 当成 1780 DIP，三栏直接排出窗口。
        let scale = window.scale_factor();
        let size = window.bounds().size;
        let f = (
            f32::from(size.width) / scale,
            f32::from(size.height) / scale,
        );
        if (self.frame.0 - f.0).abs() > 0.5 || (self.frame.1 - f.1).abs() > 0.5 {
            self.frame = f;
        }
        h_flex()
            .items_stretch()
            .size_full()
            .bg(t.background)
            .text_color(t.foreground)
            .child(self.render_nav(cx))
            .child(v_flex().flex_1().min_w_0().h_full().child(self.render_page(cx)))
    }
}

impl AppState {
    fn nav_icon(page: Page) -> &'static str {
        match page {
            Page::Setup => "设置",
            Page::Progress => "进度",
            Page::Results => "结果",
            Page::Cache => "缓存",
        }
    }

    fn render_nav(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let mut nav = v_flex()
            .w(px(NAV_W))
            .flex_shrink_0()
            .h_full()
            .py_2()
            .gap_1()
            .items_center()
            .bg(t.background)
            .border_r_1()
            .border_color(t.border);

        for page in Page::ALL {
            let active = self.page == page;
            let selected = if active { t.sel } else { t.background };
            let icon_color = if active {
                t.primary
            } else {
                t.muted_foreground
            };
            nav = nav.child(
                div()
                    .id(("nav", page as usize))
                    .w(px(44.))
                    .h(px(44.))
                    .rounded(px(8.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .bg(selected)
                    .text_color(icon_color)
                    .hover(|s| s.bg(t.muted))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.page = page;
                        cx.notify();
                    }))
                    .child(Self::nav_icon(page)),
            );
        }
        nav.into_any_element()
    }

    fn render_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        if matches!(self.page, Page::Results) && self.compare.is_some() {
            return self.render_compare(cx);
        }
        match self.page {
            Page::Setup => self.render_setup(cx),
            Page::Progress => self.render_progress(cx),
            Page::Results => self.render_results(cx),
            Page::Cache => self.render_cache(cx),
        }
    }

    fn page_head(&self, cx: &mut Context<Self>, chip: Option<String>) -> AnyElement {
        let t = tokens(cx);
        v_flex()
            .h(px(PAGE_HEAD))
            .flex_shrink_0()
            .px_6()
            .pt_5()
            .gap_1()
            .border_b_1()
            .border_color(t.border)
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.page.title()),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(t.muted_foreground)
                    .child(self.page.hint()),
            )
            .when_some(chip, |el, chip| {
                el.child(
                    div()
                        .mt_1()
                        .px_2()
                        .py_1()
                        .rounded(px(6.))
                        .bg(t.muted)
                        .text_xs()
                        .text_color(t.muted_foreground)
                        .child(chip),
                )
            })
            .into_any_element()
    }

    fn card(&self, cx: &mut Context<Self>, title: &str) -> gpui::Div {
        let t = tokens(cx);
        v_flex()
            .gap_3()
            .p_4()
            .rounded(px(10.))
            .bg(t.surface)
            .border_1()
            .border_color(t.border)
            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(title.to_string()))
    }

    // ── 扫描设置 ───────────────────────────────────────────────────────

    fn render_setup(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let chip = if self.roots.is_empty() {
            Some("还没有结果：选定位置与确认级别后开扫".to_string())
        } else {
            Some(format!(
                "{} 个位置 · 最小 {} · {}",
                self.roots.len(),
                human(self.min_size),
                self.confirm.label()
            ))
        };

        let mut roots_card = self.card(cx, "扫描位置")
            .child(
                Button::new("pick-folder")
                    .label("＋ 添加文件夹")
                    .on_click(cx.listener(|this, _, _, cx| this.pick_folder(cx))),
            );

        if self.roots.is_empty() {
            roots_card = roots_card.child(
                div()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child("可以加多个磁盘与移动硬盘，慢盘会自动降级为采样确认"),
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
                        .child("最小文件"),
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
                        .child("确认级别"),
                )
                .children([Confirm::Sample, Confirm::Full, Confirm::Byte].iter().map(|&c| {
                    let active = self.confirm == c;
                    Button::new(("confirm", c as usize))
                        .label(c.label())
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
                .label("＋ 添加保护文件夹")
                .on_click(cx.listener(|this, _, _, cx| this.pick_protect_dir(cx))),
        );
        if self.protected.is_empty() {
            prot = prot.child(
                div()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child("比如放证件、原片、归档的目录；组内命中保护区的文件不会被勾成待删"),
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

        let mut right = self.card(cx, "预计开销");
        right = right
            .child(kv(cx, "位置数", self.roots.len().to_string()))
            .child(kv(cx, "最小文件", human(self.min_size)))
            .child(kv(cx, "确认级别", self.confirm.label().to_string()))
            .child(
                div()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child("扫描不改动文件；任何删除都进回收站。"),
            )
            .child(
                Button::new("start-scan")
                    .primary()
                    .label("开始扫描")
                    .on_click(cx.listener(|this, _, _, cx| this.start_scan(cx))),
            );

        v_flex()
            .size_full()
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
                            .flex_1()
                            .min_w_0()
                            .gap_4()
                            .child(roots_card)
                            .child(opts)
                            .child(prot),
                    )                    .child(div().w(px(320.)).child(right)),
            )
            .into_any_element()
    }

    // ── 扫描进度 ───────────────────────────────────────────────────────

    fn render_progress(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let stage_ix = self.stage.map(stage_index);

        let mut ledger = self.card(cx, "阶段");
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
                    .child(div().w(px(90.)).text_sm().child(stage.label()))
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
                    .label("边扫边看结果")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.page = Page::Results;
                        cx.notify();
                    })),
            );

        v_flex()
            .size_full()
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

    pub fn selected_group(&self) -> Option<&GroupRow> {
        self.groups.get(self.selected)
    }

    fn focus_path(&self) -> Option<PathBufLite> {
        let g = self.selected_group()?;
        let f = g.files.get(self.focus_file.min(g.files.len().saturating_sub(1)))?;
        Some(PathBufLite {
            path: f.path.clone(),
            is_image: f.is_image(),
        })
    }

    fn render_results(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);

        if self.groups.is_empty() {
            return v_flex()
                .size_full()
                .child(self.page_head(cx, self.banner.clone()))
                .child(
                    v_flex()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .child(div().text_sm().child("还没有结果"))
                        .child(
                            div()
                                .text_xs()
                                .text_color(t.muted_foreground)
                                .child("去「扫描设置」选好位置后开扫；扫描过程中也能切回来看"),
                        ),
                )
                .into_any_element();
        }

        let count = self.groups.len();
        let list = uniform_list("groups", count, cx.processor(
            |this: &mut AppState, range: std::ops::Range<usize>, _window, cx| {
                range
                    .map(|ix| this.render_group_row(ix, cx).into_any_element())
                    .collect::<Vec<_>>()
            },
        ))
        .h_full();

        // 显式算像素，不用 flex 分摊：GPUI 里长路径会把 flex 子项撑到 min-content，
        // 结果预览列和底部执行条直接被挤出窗口。
        //
        // 宽度还得跟屏幕走：这台机是 1920×1080 @200%，逻辑只有 960×540，
        // 三栏按 308/372 硬排必然溢出，所以按阈值收窄。
        let (win_w, win_h) = self.frame;
        let (list_w, preview_w) = if win_w >= 1180. {
            (LIST_W, PREVIEW_W)
        } else if win_w >= 880. {
            (248., 296.)
        } else {
            (212., 0.)
        };
        let body_h = (win_h - PAGE_HEAD - RULE_BAR_H - BAR_H).max(200.);
        let detail_w = (win_w - NAV_W - list_w - preview_w).max(300.);

        let groups_pane = v_flex()
            .w(px(list_w))
            .flex_shrink_0()
            .h(px(body_h))
            .border_r_1()
            .border_color(t.border)
            .child(list);

        let mut row = h_flex()
            .w(px(win_w - NAV_W))
            .h(px(body_h))
            .flex_shrink_0()
            .overflow_hidden()
            .child(groups_pane)
            .child(self.render_group_detail(cx, detail_w, body_h));
        if preview_w > 0. {
            row = row.child(self.render_preview(cx, preview_w, body_h));
        }

        v_flex()
            .size_full()
            .bg(t.background)
            .text_color(t.foreground)
            .child(self.page_head(cx, self.banner.clone()))
            .child(self.render_rule_bar(cx))
            .child(row)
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
            .h(px(52.))
            .px_3()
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
                        .child("候选"),
                )
            })
            .into_any_element()
    }

    fn render_group_detail(&mut self, cx: &mut Context<Self>, w: f32, h: f32) -> AnyElement {
        let t = tokens(cx);        let Some(g) = self.groups.get(self.selected) else {
            return div().into_any_element();
        };
        let group_ix = self.selected;
        let size = g.size;
        let hash = g.hash;
        let files: Vec<_> = g.files.clone();

        let header = h_flex()
            .gap_3()
            .pb_3()
            .border_b_1()
            .border_color(t.border)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_sm().child(format!("{} 个文件 · 每个 {}", files.len(), human(size))))
                    .child(
                        div()
                            .text_xs()
                            .text_color(t.muted_foreground)
                            .child(format!("BLAKE3 {}…", short_hash(&hash))),
                    ),
            )
            .child(
                Button::new("open-compare")
                    .label("对比")
                    .on_click(cx.listener(|this, _, _, cx| this.open_compare(cx))),
            )
            .child(
                Button::new("keep-group-rule")
                    .label("整组按规则")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(g) = this.groups.get(group_ix) {
                            if let Some(first) = g.files.first() {
                                let path = first.path.clone();
                                this.keep_only(group_ix, 0, cx);
                                let _ = path;
                            }
                        }
                    })),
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
                                .child("保护区"),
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
            .w(px(w))
            .h(px(h))
            .flex_shrink_0()
            .min_w_0()
            .overflow_hidden()
            .p_4()
            .gap_3()
            .child(header)
            .child(div().flex_1().min_h_0().w_full().child(rows))
            .into_any_element()
    }

    fn render_preview(&mut self, cx: &mut Context<Self>, w: f32, h: f32) -> AnyElement {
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
            .w(px(w))
            .h(px(h))
            .flex_shrink_0()
            .p_4()
            .gap_3()
            .border_l_1()
            .border_color(t.border)
            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("预览"));

        let mut body = div()
            .w_full()
            .h(px(220.))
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
                body = body.child(
                    img(src)
                        .w_full()
                        .h_full()
                        .object_fit(ObjectFit::Contain),
                );
            }
            _ => {
                body = body.child(
                    div()
                        .text_xs()
                        .text_color(t.muted_foreground)
                        .child("没有可预览的图片"),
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
                                    .label("只保留这张")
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

    /// 结果页顶部的规则芯片栏 —— 对应原型 `.rule-bar`，定高 43。
    ///
    /// 规则是"视图"：它只决定未改判组的默认勾选，改判结果不会被它覆盖，
    /// 所以这里只读展示，不提供开关（原型的规则栏也是纯展示 + 一个总览动作）。
    fn render_rule_bar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let chips = ["① 名字更短优先", "② 无副本标记优先", "③ 保护区不删"];

        let mut bar = h_flex()
            .h(px(43.))
            .flex_shrink_0()
            .px_4()
            .gap_2()
            .items_center()
            .border_b_1()
            .border_color(t.border)
            .child(
                div()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child("保留规则"),
            );

        for c in chips {
            bar = bar.child(
                div()
                    .px_2()
                    .py_1()
                    .rounded(px(6.))
                    .bg(t.muted)
                    .border_1()
                    .border_color(t.border)
                    .text_xs()
                    .text_color(t.foreground)
                    .child(c),
            );
        }

        bar = bar.child(div().flex_1())
            .child(
                div()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child("排序"),
            );

        for key in SortKey::ALL {
            let active = self.sort == key;
            bar = bar.child(
                Button::new(("sort", key as usize))
                    .label(key.label())
                    .when(active, |b| b.primary())
                    .on_click(cx.listener(move |this, _, _, cx| this.set_sort(key, cx))),
            );
        }

        bar.into_any_element()
    }

    fn render_action_bar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let delete_n = self.delete_paths().len();
        let bytes = self.pending_bytes();
        let groups = self.groups.len();
        let keep_n: usize = self.groups.iter().map(|g| g.files.len()).sum::<usize>() - delete_n;

        h_flex()
            // 执行条在导航右侧的页面列里，所以宽度要减掉导航，否则最右按钮被切掉。
            .w(px(self.frame.0 - NAV_W))
            .h(px(BAR_H))
            .flex_shrink_0()
            .overflow_hidden()
            .px_4()
            .gap_3()
            .items_center()
            .border_t_1()
            .border_color(t.border)
            .bg(t.surface)
            // 统计块：占据中间弹性空间。窗口窄时优先压缩它，
            // 右侧按钮用 flex_shrink_0 锚住，绝不会被挤出窗口。
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .gap_4()
                    .child(stat(cx, "组", groups.to_string()))
                    .child(stat(cx, "待删", delete_n.to_string()))
                    .child(stat(cx, "保留", keep_n.to_string()))
                    .child(stat(cx, "可释放", human(bytes))),
            )
            // 改判槽位：定宽，最近一次改判的痕迹落在这里，不挤动任何一行。
            .child(
                h_flex()
                    .w(px(150.))
                    .flex_shrink_0()
                    .h_full()
                    .items_center()
                    .child(
                        div()
                            .text_xs()
                            .text_color(t.muted_foreground)
                            .truncate()
                            .child(match self.last_action.as_deref() {
                                Some(a) => a.to_string(),
                                None => "尚无改判".to_string(),
                            }),
                    ),
            )
            .child(div().w(px(8.)).flex_shrink_0())
            .child(
                Button::new("restore-rules")
                    .label("重判")
                    .on_click(cx.listener(|this, _, _, cx| this.restore_rules(cx))),
            )
            .child(
                Button::new("undo")
                    .label("撤销")
                    .on_click(cx.listener(|this, _, _, cx| this.undo(cx))),
            )
            .child(
                Button::new("redo")
                    .label("重做")
                    .on_click(cx.listener(|this, _, _, cx| this.redo(cx))),
            )
            .child(
                Button::new("keep-all")
                    .label("全部保留")
                    .on_click(cx.listener(|this, _, _, cx| this.keep_all(cx))),
            )
            .child(
                Button::new("execute")
                    .label(format!("移入回收站 · {}", delete_n))
                    .on_click(cx.listener(|this, _, _, cx| this.execute(cx))),
            )
            .into_any_element()
    }

    // ── 对比视图 ───────────────────────────────────────────────────────

    /// 原型里的"比对"：中间一根分割线，左边 A、右边 B，线可以拖。
    ///
    /// 几何全部显式计算（`self.frame` 减导航与留白），因为要拿鼠标的窗口坐标
    /// 反推分割线比例——不依赖任何测量回调，事件里减原点就行。
    fn render_compare(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let Some(cmp) = self.compare else {
            return div().into_any_element();
        };
        let Some(g) = self.selected_group() else {
            return div().into_any_element();
        };
        if g.files.len() < 2 {
            return div().into_any_element();
        }
        let files = g.files.clone();
        let ia = cmp.a.min(files.len() - 1);
        let ib = cmp.b.min(files.len() - 1);
        let (win_w, win_h) = self.frame;

        const PAD: f32 = 24.;
        const TOP: f32 = 56.;
        const STRIP: f32 = 112.;
        let area_w = (win_w - NAV_W - PAD * 2.).max(160.);
        let area_h = (win_h - TOP - STRIP).max(120.);
        let split_px = area_w * cmp.split;

        let fa = files[ia].clone();
        let fb = files[ib].clone();
        self.ensure_thumb(&fa.path, fa.size, fa.mtime, cx);
        self.ensure_thumb(&fb.path, fb.size, fb.mtime, cx);
        let img_a = self.image_for(&fa.path);
        let img_b = self.image_for(&fb.path);

        // 头：文件名 + 模式 + 关闭
        let mut head = h_flex()
            .h(px(TOP))
            .flex_shrink_0()
            .px_4()
            .gap_3()
            .items_center()
            .border_b_1()
            .border_color(t.border)
            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("对比"))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child(format!("A · {}", fa.name)),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child(format!("B · {}", fb.name)),
            )
            .child(div().flex_1());

        for mode in CompareMode::ALL {
            let active = cmp.mode == mode;
            head = head.child(
                Button::new(("cmp-mode", mode as usize))
                    .label(mode.label())
                    .when(active, |b| b.primary())
                    .on_click(cx.listener(move |this, _, _, cx| this.set_compare_mode(mode, cx))),
            );
        }
        head = head.child(
            Button::new("cmp-close")
                .label("关闭")
                .on_click(cx.listener(|this, _, _, cx| this.close_compare(cx))),
        );

        // 图区
        let area = if cmp.mode == CompareMode::Split {
            let left = div()
                .absolute()
                .left_0()
                .top_0()
                .w(px(split_px))
                .h_full()
                .overflow_hidden()
                .child(
                    img(img_a.clone())
                        .w(px(area_w))
                        .h_full()
                        .object_fit(ObjectFit::Contain),
                );
            let right = div()
                .absolute()
                .left(px(split_px))
                .top_0()
                .w(px(area_w - split_px))
                .h_full()
                .overflow_hidden()
                .child(
                    img(img_b.clone())
                        .w(px(area_w))
                        .h_full()
                        .ml(px(-split_px))
                        .object_fit(ObjectFit::Contain),
                );
            let divider = div()
                .absolute()
                .left(px(split_px - 1.))
                .top_0()
                .w(px(2.))
                .h_full()
                .bg(t.primary);

            div()
                .relative()
                .w(px(area_w))
                .h(px(area_h))
                .rounded(px(10.))
                .overflow_hidden()
                .bg(t.muted)
                .border_1()
                .border_color(t.border)
                .child(left)
                .child(right)
                .child(divider)
                .on_mouse_move(cx.listener(move |this, ev: &MouseMoveEvent, _w, cx| {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        let x = f32::from(ev.position.x) - (NAV_W + PAD);
                        this.set_compare_split(x / area_w, cx);
                    }
                }))
        } else {
            let half = (area_w - 8.) / 2.;
            h_flex()
                .w(px(area_w))
                .h(px(area_h))
                .gap_2()
                .child(
                    div()
                        .w(px(half))
                        .h_full()
                        .rounded(px(10.))
                        .overflow_hidden()
                        .bg(t.muted)
                        .border_1()
                        .border_color(t.border)
                        .child(
                            img(img_a.clone())
                                .w_full()
                                .h_full()
                                .object_fit(ObjectFit::Contain),
                        ),
                )
                .child(
                    div()
                        .w(px(half))
                        .h_full()
                        .rounded(px(10.))
                        .overflow_hidden()
                        .bg(t.muted)
                        .border_1()
                        .border_color(t.border)
                        .child(
                            img(img_b.clone())
                                .w_full()
                                .h_full()
                                .object_fit(ObjectFit::Contain),
                        ),
                )
        };

        // 底部缩略图条：点一下决定它是 A 还是 B。
        let mut strip = h_flex()
            .h(px(STRIP - 24.))
            .w(px(area_w))
            .gap_2()
            .items_center()
            .overflow_hidden();

        for (ix, f) in files.iter().enumerate() {
            let is_a = ix == ia;
            let is_b = ix == ib;
            let border = if is_a {
                t.primary
            } else if is_b {
                t.warn
            } else {
                t.border
            };
            self.ensure_thumb(&f.path, f.size, f.mtime, cx);
            let strip_src = self.image_for(&f.path);
            let badge = if is_a {
                "A"
            } else if is_b {
                "B"
            } else {
                ""
            };
            strip = strip.child(
                v_flex()
                    .gap_1()
                    .items_center()
                    .child(
                        div()
                            .id(("thumb", ix))
                            .relative()
                            .w(px(64.))
                            .h(px(64.))
                            .rounded(px(6.))
                            .overflow_hidden()
                            .border_1()
                            .border_color(border)
                            .bg(t.muted)
                            .on_click(cx.listener(move |this, _ev: &ClickEvent, _, cx| {
                                this.set_compare_side(true, ix, cx);
                            }))
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(move |this, _ev, _, cx| {
                                    this.set_compare_side(false, ix, cx);
                                }),
                            )
                            .child(
                                img(strip_src)
                                    .w_full()
                                    .h_full()
                                    .object_fit(ObjectFit::Cover),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left_0()
                                    .top_0()
                                    .px_1()
                                    .bg(t.background)
                                    .text_xs()
                                    .text_color(border)
                                    .child(badge.to_string()),
                            ),
                    )
                    .child(
                        div()
                            .w(px(64.))
                            .truncate()
                            .text_xs()
                            .text_color(t.muted_foreground)
                            .child(f.name.clone()),
                    ),
            );
        }

        v_flex()
            .size_full()
            .bg(t.background)
            .text_color(t.foreground)
            .child(head)
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .p(px(PAD))
                    .gap_3()
                    .items_center()
                    .child(area)
                    .child(strip),
            )
            .into_any_element()
    }

    // ── 缓存与索引 ─────────────────────────────────────────────────────

    fn render_cache(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let mut left = self.card(cx, "本轮扫描");
        left = left
            .child(kv(cx, "扫描文件", self.stats.files_seen.to_string()))
            .child(kv(cx, "参与比对", self.stats.candidates.to_string()))
            .child(kv(
                cx,
                "读到的字节",
                human(self.stats.prefix_bytes + self.stats.full_bytes),
            ))
            .child(kv(cx, "重复组", self.groups.len().to_string()))
            .child(kv(cx, "可释放", human(self.stats.wasted_bytes)))
            .child(kv(cx, "缓存命中", self.stats.cache_hits.to_string()));

        let mut right = self.card(cx, "索引缓存");
        let idx = &self.index_stat;
        let total_full = self.stats.full_bytes + self.stats.cache_hits;
        let hit_pct = if total_full > 0 {
            format!(
                "{:.0}%（{} / {} 个文件）",
                self.stats.cache_hits as f64 * 100. / total_full as f64,
                self.stats.cache_hits,
                total_full
            )
        } else {
            "—".to_string()
        };
        right = right
            .child(kv(cx, "索引条目", idx.entries.to_string()))
            .child(kv(cx, "本轮命中", self.stats.cache_hits.to_string()))
            .child(kv(cx, "命中率", hit_pct))
            .child(kv(
                cx,
                "索引文件",
                if idx.bytes > 0 {
                    human(idx.bytes)
                } else {
                    "—".to_string()
                },
            ))
            .child(kv(
                cx,
                "位置",
                idx.path.to_string_lossy().to_string(),
            ))
            .child(
                div()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child(
                        "按 (路径, 大小, mtime) 记账：文件没动过就直接复用全量 BLAKE3，\
                         删完再扫不必重读；改过一个字节就自动重算。",
                    ),
            )
            .child(
                Button::new("clear-index")
                    .label("清空索引")
                    .on_click(cx.listener(|this, _, _, cx| this.clear_index(cx))),
            )
            .child(div().h(px(1.)).w_full().bg(t.border))
            .child(kv(cx, "已生成缩略图", self.thumbs.len().to_string()))
            .child(kv(
                cx,
                "缩略图占用",
                human(crate::thumbs::disk_usage()),
            ))
            .child(
                div()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child("列表与对比只读 320px 缩略图，原图最多同时驻留一张；缩略图可随时清空重建。"),
            )
            .child(
                Button::new("clear-thumbs")
                    .label("清空缩略图")
                    .on_click(cx.listener(|this, _, _, cx| this.clear_thumbs(cx))),
            );

        v_flex()
            .size_full()
            .child(self.page_head(cx, None))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_start()
                    .gap_4()
                    .px_6()
                    .pb_6()
                    .child(div().flex_1().min_w_0().child(left))
                    .child(div().w(px(320.)).child(right)),
            )
            .into_any_element()
    }
}

struct PathBufLite {
    path: std::path::PathBuf,
    is_image: bool,
}

/// 主题色的**拷贝**快照，取值与原型 `design/prototype.html` 的 `[data-theme="dark"]` 一致。
///
/// 为什么不用库里的 `cx.theme()`：
/// 1. 它借的是 `&mut Context`，留成局部变量后所有 `cx.listener(...)` 都撞借用检查；
/// 2. 原型已经定稿，颜色是产品决定，不该随组件库默认主题漂移。
#[derive(Clone, Copy)]
#[allow(dead_code)] // 调色板按原型整体搬运，个别颜色留给后续区块
struct Tokens {
    /// --bg 页面底色
    background: Hsla,
    /// --surface 卡片
    surface: Hsla,
    /// --surface-2 次级块 / hover
    muted: Hsla,
    /// --fg
    foreground: Hsla,
    /// --muted
    muted_foreground: Hsla,
    /// --border
    border: Hsla,
    /// --border-strong
    border_strong: Hsla,
    /// --primary
    primary: Hsla,
    /// --primary-fg
    primary_fg: Hsla,
    /// --danger
    danger: Hsla,
    /// --success
    success: Hsla,
    /// --warn
    warn: Hsla,
    /// --sel 选中行
    sel: Hsla,
}

fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}

fn tokens(_app: &App) -> Tokens {
    Tokens {
        background: c(0x0c0d0f),
        surface: c(0x131519),
        muted: c(0x181b20),
        foreground: c(0xe9ebee),
        muted_foreground: c(0x8d939c),
        border: c(0x23272d),
        border_strong: c(0x2f343c),
        primary: c(0x6f9dff),
        primary_fg: c(0x08101f),
        danger: c(0xe9685f),
        success: c(0x4fbf8b),
        warn: c(0xd8a950),
        sel: c(0x1b2029),
    }
}

/// 底部执行条的单个统计块：标签在上、数值在下，宽度由父级定宽控制。
fn stat(cx: &mut Context<AppState>, label: &str, value: String) -> AnyElement {
    let t = tokens(cx);
    v_flex()
        .gap_0p5()
        .child(
            div()
                .text_xs()
                .text_color(t.muted_foreground)
                .child(label.to_string()),
        )
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(value),
        )
        .into_any_element()
}

fn kv(cx: &mut Context<AppState>, key: &str, value: String) -> AnyElement {
    let t = tokens(cx);    h_flex()
        .justify_between()
        .child(div().text_xs().text_color(t.muted_foreground).child(key.to_string()))
        .child(div().text_sm().child(value))
        .into_any_element()
}

fn short_hash(h: &[u8; 32]) -> String {    let mut s = String::new();
    for b in &h[..8] {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

fn stage_index(s: Stage) -> usize {
    match s {
        Stage::Enumerate => 0,
        Stage::Prefix => 1,
        Stage::Full => 2,
        Stage::Verify => 3,
    }
}
