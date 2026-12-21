//! 相似图页的空态与右列详情：像到什么程度、各自在哪个目录。

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::i18n::t as tr;
use crate::state::*;

impl AppState {
    pub(super) fn sim_empty(
        &mut self,
        cx: &mut Context<Self>,
        title: &'static str,
        hint: &str,
        action: Option<&'static str>,
    ) -> AnyElement {
        let mut empty = EmptyState::new(tr(title), hint.to_string())
            .title_size(14.)
            .hint_width(420.);
        if let Some(label) = action {
            empty = empty.child(
                Button::new("sim-run")
                    .label(tr(label))
                    .primary()
                    .disabled(self.sim.images.is_empty())
                    .on_click(cx.listener(|this, _, _, cx| this.start_similar(cx))),
            );
        } else if !self.similar {
            empty = empty.child(
                Button::new("sim-goto-setup")
                    .label(tr("去扫描设置"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.page = Page::Setup;
                        cx.notify();
                    })),
            );
        }
        empty.into_any_element()
    }

    // ── 列表 + 详情 ────────────────────────────────────────────────────

    pub(super) fn render_sim_detail(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let Some(g) = self.selected_sim_group().cloned() else {
            return div().into_any_element();
        };
        let (lo, hi) = g.similarity_range();
        let mut grid = h_flex()
            .flex_wrap()
            .gap_3()
            .items_start()
            .w_full()
            .min_w_0();
        for (fi, f) in g.files.iter().enumerate() {
            self.ensure_thumb(&f.path, f.size, f.mtime, cx);
            let src = self.image_for(&f.path);
            let pct = g.similarity(fi);
            let dims = g
                .pixels(fi)
                .map(|(w, h)| format!("{w}×{h}"))
                .unwrap_or_else(|| "尺寸未知".to_string());
            let path = f.path.clone();
            let dir = f.path.parent().map(|p| p.to_path_buf());
            let ctx_path = f.path.clone();
            grid = grid.child(
                FileCard::new(
                    ("sim-tile", fi),
                    format!("{} 相似度 {}%", f.name, pct),
                )
                .visual(img(src).size_full().object_fit(ObjectFit::Cover))
                .name(f.name.clone())
                .sub(f.dir.clone())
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
                            StatusTag::new(if fi == 0 {
                                tr("领队").to_string()
                            } else {
                                format!("{pct}%")
                            })
                            .pad(4., 0.)
                            .radius(4.),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(t.muted_foreground)
                                .child(dims),
                        )
                        .child(div().flex_1()),
                )
                .child(
                    h_flex()
                        .gap_1()
                        .child(
                            Button::new(("sim-reveal", fi))
                                .small()
                                .ghost()
                                .label(tr("显示"))
                                .tooltip(tr("在资源管理器中显示"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.reveal(&path, cx);
                                })),
                        )
                        .child(
                            Button::new(("sim-protect", fi))
                                .small()
                                .ghost()
                                .label(tr("保护此文件夹"))
                                .disabled(dir.is_none())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(d) = dir.clone() {
                                        this.protect_dir(d, cx);
                                    }
                                })),
                        ),
                ),
            );
        }

        v_flex()
            .id("sim-detail")
            .h_full()
            .w_full()
            .flex_shrink_0()
            .min_w_0()
            .overflow_y_scroll()
            .p_4()
            .gap_3()
            .child(
                v_flex()
                    .gap_1()
                    .pb_3()
                    .border_b_1()
                    .border_color(t.border)
                    .child(
                        div()
                            .text_sm()
                            .child(format!("{} 张相似图片 · 相似度 {}–{}%", g.files.len(), lo, hi)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(t.muted_foreground)
                            .child(tr(
                                "领队是尺寸最大的一张；其余每张的百分比都是与领队的 dHash 相似度。",
                            )),
                    ),
            )
            .child(grid)
            .into_any_element()
    }
}
