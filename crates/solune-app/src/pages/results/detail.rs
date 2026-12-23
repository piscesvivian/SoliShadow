//! 中列：选中组的详情（行内的文件卡片、处置按钮与文件信息表）。

use super::page::{GROUPS_W, MAX_TILES, PREVIEW_W};
use super::util::{ext_of, ext_of_file, full_path};
use crate::app::*;
use crate::components::{FileCard, FileMark};
use crate::i18n::t as tr;
use crate::i18n::tf;
use crate::state::*;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::{Disableable as _, Sizable as _, button::Button, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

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
        // 详情头的「分辨率」要真实值：没开「像素更高」规则时 `ensure_dims` 不会跑，
        // 这里对本组第一张图单独补读一次文件头（与预览面板共用同一条去重通道）。
        if let Some(f) = g.files.first() {
            if f.is_image() && !self.dims.contains_key(&f.path) {
                self.ensure_dims_for(&f.path, cx);
            }
        }
        // 原型 `.files-meta` 是「N 个内容相同的文件 · 可释放 X · 分辨率」一句自然折行：
        // 中列这段只有 ≈150 px，正好折成两行（第一行到「可释放」，第二行是体积 + 尺寸）。
        // 之前把整句塞进一行会导致折成三行，头高从 81 px 变成 99 px。
        let kind = match dims {
            Some((w, h)) => format!("{w} × {h} px"),
            None => tf("{} 文件", &[&ext_of(&g)]),
        };
        let meta = tf(
            "{} 个内容相同的文件 · 可释放 {} · {}",
            &[&total, &human(g.wasted()), &kind],
        );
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
                            .child(meta),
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
                            .ghost()
                            // `.btn.sm` = 26 高 / 12 号字 / 左右 8 px。组件的字号走
                            // `button_text_size(size)`，外层 `text_size` 不进标签，
                            // 所以用 xsmall 拿 12 px，再盖回高度与内边距。
                            .xsmall()
                            .h(px(26.))
                            .px(px(6.))
                            .label(tr("保留最旧名"))
                            .on_click(cx.listener(move |this, _, _, cx| this.keep_best(pos, cx))),
                    ))
                    .child(clickable(
                        "btn-del-rest",
                        Button::new("del-rest")
                            .ghost()
                            .xsmall()
                            .h(px(26.))
                            .px(px(6.))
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
        let content = (self.frame.0 - NAV_W - GROUPS_W - preview_w - 32. - SCROLLBAR_W).max(168.);
        let cols = (((content + 12.) / (168. + 12.)).floor() as usize).max(1);
        let tile_w = (content - 12. * (cols - 1) as f32) / cols as f32;
        let mut grid = h_flex()
            .flex_wrap()
            .gap_3()
            .items_start()
            .w(px(content))
            .min_w_0();
        for (fi, f) in files.iter().enumerate() {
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

            let dim = if kept { 1. } else { 0.45 };
            let mut visual = div()
                .id(("tile-visual", fi))
                .test_support()
                .relative()
                .w_full()
                .h_full()
                // 缩略图圆角要落在这一层：图片还没生成时这里是占位块，
                // 只给 `img` 加圆角的话，占位态看起来就是直角。
                .rounded(px(crate::app::design::control::THUMB_RADIUS))
                .overflow_hidden()
                .flex()
                .items_center()
                .justify_center();
            if is_image {
                match src {
                    Some(src) => {
                        // 删除态照原型 `.tile.mark-del .thumb img{opacity:.45; filter:grayscale(.25)}`：
                        // 透明度 0.45 + 灰度 25%（轻微去色，不是整体黑白）。
                        // GPUI 的 `grayscale` 只有开/关，所以叠一层 25% 不透明的灰度图来得到
                        // 25% 去色，再把两层一起按 0.45 压淡；这样角标/序号仍是全不透明。
                        let mut media = div()
                            .relative()
                            .size_full()
                            .opacity(dim)
                            .child(
                                img(src.clone())
                                    .size_full()
                                    .rounded(px(6.))
                                    .object_fit(ObjectFit::Cover),
                            );
                        if !kept {
                            media = media.child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .left_0()
                                    .size_full()
                                    .child(
                                        img(src)
                                            .size_full()
                                            .object_fit(ObjectFit::Cover)
                                            .grayscale(true)
                                            .opacity(0.25),
                                    ),
                            );
                        }
                        visual = visual.child(media);
                    }
                    None => {
                        visual = visual.child(
                            div()
                                .size_full()
                                .opacity(dim)
                                .child(Skeleton::fill()),
                        );
                    }
                }
            } else {
                visual = visual.child(
                    div()
                        .opacity(dim)
                        .text_size(px(15.))
                        .text_color(t.muted_foreground)
                        .child(ext_of_file(f)),
                );
            }
            // 序号角标（原型 .thumb .rank）：按组内顺序，一眼看出哪份是第几张。
            // 形状按验收口径取 badge 的方形圆角（3 px），不用圆形。
            visual = visual.child(
                div()
                    .absolute()
                    .top(px(6.))
                    .right(px(6.))
                    .size(px(18.))
                    .rounded(px(3.))
                    // 两态统一成原型的深色实心角标 + 白字；不要跟着判定态改可见度。
                    .bg(gpui::rgba(0x0000008c))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(10.))
                    .text_color(gpui::white())
                    .child(format!("{}", fi + 1)),
            );

            // 原型 `.badge.keep` / `.badge.del`：20 高、左右 7 px、3 px 圆角、11 号字，
            // 底色就是 soft 档的绿 / 红（不额外垫白底、不描边）。
            let soft = if protected {
                t.primary_soft
            } else if kept {
                t.success_soft
            } else {
                t.danger_soft
            };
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
                TagTone::Success
            })
            .bg(Some(soft))
            // 原型 `.badge`：20 高、左右 7 px、3 px 圆角、11 号字。
            .pad(crate::app::design::control::BADGE_PAD, 0.)
            .height(crate::app::design::control::BADGE_H)
            .font(crate::app::design::fs::XS)
            .radius(3.);

            grid = grid.child(
                FileCard::new(("tile", fi), f.name.clone())
                    .visual(visual)
                    .width(tile_w)
                    .thumb_ratio(4. / 3.)
                    .corner(status)
                    .name(f.name.clone())
                    // 次行给完整目录（省略交给控件，省略号在左边），悬停给完整路径。
                    .sub(f.dir.clone())
                    .tip(full_path(&f))
                    .focused(focus)
                    .mark(if kept {
                        FileMark::Keep
                    } else {
                        FileMark::Delete
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.focus_file = fi;
                        cx.notify();
                    }))
                    .on_right_click(cx.listener(move |this, e: &MouseUpEvent, _, cx| {
                        this.open_ctx_menu(
                            ctx_path.clone(),
                            f32::from(e.position.x),
                            f32::from(e.position.y),
                            cx,
                        );
                    }))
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
                                    .ghost()
                                    .h(px(crate::app::design::control::TILE_TOGGLE_H))
                                    .px(px(6.))
                                    .rounded(px(3.))
                                    .text_size(px(11.))
                                    // 原型 `.tile-toggle.keep` / `.tile-toggle.del`：
                                    // 绿字绿底 / 红字红底，不是主色蓝底。
                                    .bg(if kept {
                                        t.success_soft
                                    } else {
                                        t.danger_soft
                                    })
                                    .text_color(if kept { t.success } else { t.danger })
                                    .label(if kept {
                                        tr("改为删除")
                                    } else {
                                        tr("改为保留")
                                    })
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
                            .child(tf("还有 {} 个副本（共 {}）", &[&(total - shown), &total])),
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
