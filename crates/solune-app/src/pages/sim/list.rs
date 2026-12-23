//! 相似图三栏的中列：簇内各张图（缩略图 + 相似度）。

use gpui_kit::base::v_virtual_list;
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::component::h_flex;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::components::GroupRow;
use crate::i18n::tf;
use crate::state::*;

/// 左栏固定宽度：详情算卡片列数时要减掉它。
pub(super) const SIM_LIST_W: f32 = 300.;

impl AppState {
    pub(super) fn sim_columns(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let vis = std::rc::Rc::new(self.sim_visible());
        self.ensure_row_sizes(vis.len());
        let sizes = self.results.rows_size.clone();
        let vis_for_rows = vis.clone();
        let list = v_virtual_list(cx.entity(), "sim-groups", sizes, move |this, range, _w, cx| {
            range
                .map(|pos| {
                    let ix = vis_for_rows.get(pos).copied().unwrap_or(pos);
                    this.render_sim_row(ix, pos, cx).into_any_element()
                })
                .collect::<Vec<_>>()
        })
        .flex_1()
        .min_h_0();

        let detail = div()
            .id("sim-detail")
            .test_support()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .child(self.render_sim_detail(cx));

        let cols = h_resizable("sim-cols")
            .child(
                resizable_panel()
                    .size(px(SIM_LIST_W))
                    .size_range(px(240.)..px(560.))
                    .fixed()
                    .child(
                        div()
                            .id("sim-list")
                            .test_support()
                            .size_full()
                            .min_h_0()
                            .min_w_0()
                            .child(list),
                    ),
            )
            .child(
                resizable_panel()
                    .size_range(px(320.)..px(1600.))
                    .fixed()
                    .child(detail),
            );

        h_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .min_w_0()
            .overflow_hidden()
            .items_stretch()
            .child(div().flex_1().min_w_0().child(cols))
            .into_any_element()
    }

    pub(super) fn render_sim_row(&mut self, group_ix: usize, pos: usize, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let selected = pos == self.selected;
        let Some(g) = self.sim.groups.get(group_ix).cloned() else {
            return div().into_any_element();
        };
        let lead = g.files[0].clone();
        self.ensure_thumb(&lead.path, lead.size, lead.mtime, cx);
        let src = self.image_for(&lead.path);
        let (lo, hi) = g.similarity_range();
        let thumb = div()
            .w(px(44.))
            .h(px(44.))
            .flex_shrink_0()
            .rounded(px(6.))
            .overflow_hidden()
            .bg(t.border)
            .child(img(src).size_full().object_fit(ObjectFit::Cover));
        GroupRow::new(("sim-group", group_ix), lead.name.clone())
            .thumb(thumb)
            .title(lead.name.clone())
            .title_size(14.)
            .meta(tf(
                "{} 张 · 相似度 {}–{}%",
                &[&g.files.len(), &lo, &hi],
            ))
            .trailing(
                div()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child(human(lead.size)),
            )
            .selected(selected)
            .on_click(cx.listener(move |this, _, _, cx| this.select_pos(pos, cx)))
            .into_any_element()
    }

}
