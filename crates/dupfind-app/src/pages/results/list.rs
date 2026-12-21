//! 左列：分组列表的每一行（虚拟列表按行高 56 复用）。

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::components::GroupRow;
use crate::i18n::t as tr;
use crate::state::*;

use super::util::ext_of;

impl AppState {
    // ── 组列表 ─────────────────────────────────────────────────────────

    pub(super) fn render_group_row(
        &mut self,
        group_ix: usize,
        pos: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = tokens(cx);
        let selected = pos == self.selected;
        let Some(g) = self.groups.get(group_ix).cloned() else {
            return div().into_any_element();
        };

        let mut thumb = div()
            .w(px(44.))
            .h(px(44.))
            .flex_shrink_0()
            .rounded(px(6.))
            .overflow_hidden()
            .bg(t.border)
            .flex()
            .items_center()
            .justify_center();
        if g.has_image() {
            if let Some(f) = g.files.iter().find(|f| f.is_image()) {
                self.ensure_thumb(&f.path, f.size, f.mtime, cx);
                // 缩略图还没好就留占位块。把原图直接交给 `img()` 会让 GPUI 在后台
                // 读整张 5 MB 的 JPEG 再缩小，移动硬盘上要好几秒，还会跟扫描抢带宽——
                // 列表要的只是 44 px，等后台缩略图即可。
                match self.thumbs.get(&f.path) {
                    Some(src) => {
                        let src = src.clone();
                        thumb = thumb.child(img(src).w_full().h_full().object_fit(ObjectFit::Cover));
                    }
                    None => {
                        thumb = thumb.child(Skeleton::fill());
                    }
                }
            }
        } else {
            thumb = thumb.child(
                div()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child(ext_of(&g)),
            );
        }

        let name = g
            .files
            .first()
            .map(|f| f.name.clone())
            .unwrap_or_default();
        let mut row = GroupRow::new(("group", group_ix), name.clone())
            .thumb(thumb)
            .title(name)
            .meta(format!(
                "{} 个副本 · {} · {}",
                g.files.len(),
                ext_of(&g),
                g.files
                    .first()
                    .map(|f| f.dir.clone())
                    .unwrap_or_default()
            ))
            .trailing(
                div()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child(human(g.wasted())),
            )
            .selected(selected)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.select_pos(pos, cx);
            }))
            .on_right_click(cx.listener(
                move |this, e: &MouseUpEvent, _, cx| {
                    if let Some(f) = this
                        .groups
                        .get(group_ix)
                        .and_then(|g| g.files.first())
                        .map(|f| f.path.clone())
                    {
                        this.open_ctx_menu(f, f32::from(e.position.x), f32::from(e.position.y), cx);
                    }
                },
            ));
        if g.provisional {
            row = row.tag(StatusTag::new(tr("候选")).pad(6., 2.).radius(4.));
        }
        row.into_any_element()
    }
}
