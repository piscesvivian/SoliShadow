//! 中列：选中组的详情（行内的文件卡片、处置按钮与文件信息表）。

use gpui_kit::component::{button::Button, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;
use crate::app::*;
use crate::components::FileCard;
use crate::i18n::t as tr;
use crate::state::*;
use super::page::{GROUPS_W, MAX_TILES, PREVIEW_W};
use super::util::{ext_of, ext_of_file};

impl AppState {
    pub(super) fn render_group_detail(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let Some(g) = self.selected_group().cloned() else {
            return div().into_any_element();
        };
        let pos = self.selected;
        let total = g.files.len();
        let shown = if self.results.show_all_files {
            total
        } else {
            total.min(MAX_TILES)
        };
        let files: Vec<_> = g.files.iter().take(shown).cloned().collect();

        // 详情头照原型 .files-head：左边标题 + 一行元信息，右边一组动作，全是 12 px
        // 内边距、标题 15 px。哈希与规则摘要挪到预览面板的 note（原型就在那儿说校验方式）。
        let title = g
            .files
            .first()
            .map(|f| {
                std::path::Path::new(&f.name)
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| f.name.clone())
            })
            .unwrap_or_default();
        let dims = g
            .files
            .first()
            .and_then(|f| self.dims.get(&f.path).copied().flatten());
        let kind = match dims {
            Some((w, h)) => format!("{w} × {h} px"),
            None => format!("{} 文件", ext_of(&g)),
        };
        let header = h_flex()
            .id("files-head")
            .test_support()
            .w_full()
            .flex_shrink_0()
            .min_h_0()
            .p_3()
            .px_4()
            .gap_3()
            .items_start()
            .border_b_1()
            .border_color(t.border)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .id("files-title")
                            .test_support()
                            .min_w_0()
                            .truncate()
                            .text_size(px(15.))
                            // 原型 `.files-title` 行高 1.3；不写死会按组件默认行高（≈1.7em）多出 5 px。
                            .line_height(px(19.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(
                        div()
                            .id("files-meta")
                            .test_support()
                            .min_w_0()
                            .mt_0p5()
                            .text_size(px(12.))
                            .line_height(px(17.4))
                            .text_color(t.muted_foreground)
                            .child(format!(
                                "{} 个内容相同的文件 · 可释放 {} · {}",
                                total,
                                human(g.wasted()),
                                kind
                            )),
                    ),
            )
            .child(
                h_flex()
                    .flex_shrink_0()
                    .gap_1()
                    .items_center()
                    .child(clickable(
                        "btn-keep-shortest",
                        Button::new("keep-shortest")
                            .xsmall()
                            .label(tr("保留最短名"))
                            .on_click(cx.listener(move |this, _, _, cx| this.keep_best(pos, cx))),
                    ))
                    .child(clickable(
                        "btn-del-rest",
                        Button::new("del-rest")
                            .xsmall()
                            .label(tr("其余全部移入回收站…"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.keep_best(pos, cx);
                                this.confirm_execute = true;
                                cx.notify();
                            })),
                    )),
            );

        // 卡片栅格照原型 `.tiles`：`repeat(auto-fill, minmax(168px, 1fr))` + 12 px 间距。
        // GPUI 的 flex_wrap 在固定宽子项上不保证换行，所以列数与卡宽在这里算出来。
        // 竖直滚动条要和浏览器一样占位：原型那片滚动区实测被滚动条吃掉了 10 px，
        // 不减掉就会算出 183 px 的卡（原型 180 px），右侧还会多出一条缝。
        const SCROLLBAR_W: f32 = 10.;
        let preview_w = if self.frame.0 >= 1240. { PREVIEW_W } else { 0. };
        let content =
            (self.frame.0 - NAV_W - GROUPS_W - preview_w - 32. - SCROLLBAR_W).max(168.);
        let cols = (((content + 12.) / (168. + 12.)).floor() as usize).max(1);
        let tile_w = (content - 12. * (cols - 1) as f32) / cols as f32;
        let mut grid = h_flex()
            .flex_wrap()
            .gap_3()
            .items_start()
            .w(px(content))
            .min_w_0();        for (fi, f) in files.iter().enumerate() {
            let kept = self.is_kept(&f.path);
            let protected = self.is_protected(&f.path);
            let focus = fi == self.focus_file;
            let path = f.path.clone();
            let ctx_path = f.path.clone();
            let is_image = f.is_image();
            if is_image {
                self.ensure_thumb(&f.path, f.size, f.mtime, cx);
            }
            // 同组列表：缩略图没生成好之前不把原图塞给 `img()`。
            let src = if is_image {
                self.thumbs.get(&f.path).cloned()
            } else {
                None
            };

            let mut visual = div()
                .id(("tile-visual", fi))
                .test_support()
                .relative()
                .w_full()
                .h_full()
                .flex()
                .items_center()
                .justify_center();
            if is_image {
                match src {
                    Some(src) => {
                        visual = visual
                            .child(img(src).w_full().h_full().object_fit(ObjectFit::Cover));
                    }
                    None => {
                        visual = visual.child(Skeleton::fill());
                    }
                }
            } else {
                visual = visual.child(
                    div()
                        .text_size(px(15.))
                        .text_color(t.muted_foreground)
                        .child(ext_of_file(f)),
                );
            }
            // 序号角标（原型 .thumb .rank）：按组内顺序，一眼看出哪份是第几张。
            visual = visual.child(
                div()
                    .absolute()
                    .top(px(6.))
                    .right(px(6.))
                    .size(px(18.))
                    .rounded_full()
                    .bg(t.muted)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(10.))
                    .text_color(t.foreground)
                    .child(format!("{}", fi + 1)),
            );

            let status = StatusTag::new(if protected {
                tr("保护").to_string()
            } else if kept {
                tr("保留").to_string()
            } else {
                tr("删除").to_string()
            })
            .tone(if !kept {
                TagTone::Danger
            } else if protected {
                TagTone::Primary
            } else {
                TagTone::Neutral
            })
            .bg(Some(if protected { t.muted } else { t.background }))
            .pad(4., 0.)
            .radius(4.);

            grid = grid.child(
                FileCard::new(("tile", fi), f.name.clone())
                    .visual(visual)
                    .width(tile_w)
                    .thumb_ratio(4. / 3.)
                    .corner(status)
                    .name(f.name.clone())
                    .sub(f.dir.clone())
                    .focused(focus)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.focus_file = fi;
                        cx.notify();
                    }))
                    .on_right_click(cx.listener(
                        move |this, e: &MouseUpEvent, _, cx| {
                            this.open_ctx_menu(
                                ctx_path.clone(),
                                f32::from(e.position.x),
                                f32::from(e.position.y),
                                cx,
                            );
                        },
                    ))
                    .child(
                        h_flex()
                            .gap_1()
                            .items_center()
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .line_height(px(15.95))
                                    .text_color(t.muted_foreground)
                                    .child(human(f.size)),
                            )
                            .child(div().flex_1())
                            .child(
                                Button::new(("flip", fi))
                                    .xsmall()
                                    .label(if kept { tr("改为删除") } else { tr("改为保留") })
                                    .disabled(protected)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.toggle_keep(path.clone(), cx);
                                    })),
                            ),
                    ),
            );
        }

        let mut body = v_flex().gap_3();
        if total > shown {
            body = body.child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .text_xs()
                    .child(
                        div()
                            .text_color(t.muted_foreground)
                            .child(format!("还有 {} 个副本（共 {}）", total - shown, total)),
                    )
                    .child(
                        Button::new("show-all-files")
                            .small()
                            .label(tr("查看全部"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.results.show_all_files = !this.results.show_all_files;
                                cx.notify();
                            })),
                    ),
            );
        }
        body = body.child(grid);

        v_flex()
            .id("group-detail")
            .test_support()
            .h_full()
            .w_full()
            .flex_shrink_0()
            .min_w_0()
            .overflow_y_scroll()
            .gap_3()
            .child(header)
            .child(
                div()
                    .id("files-scroll")
                    .test_support()
                    .w_full()
                    .py_3()
                    .px_4()
                    .child(body),
            )
            .into_any_element()
    }
}
