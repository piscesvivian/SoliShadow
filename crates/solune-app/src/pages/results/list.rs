//! 左列：分组列表的每一行（虚拟列表按行高 56 复用）。

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::design::control;
use crate::app::*;
use crate::components::GroupRow;
use crate::i18n::tf;
use crate::state::*;

use super::util::{ext_of, full_path};

/// 组名＝这一组第一个文件的原始文件名（不带扩展名，与原型 `.gname` 一致）。
///
/// 以前对 `20220209_473490198154…` 这类名字会改显示成「父目录 · 年份」，
/// 那是把文件名换掉了；现在一律用原名，长了交给 `truncate` + 悬停的完整路径。
fn group_title(g: &crate::state::GroupRow) -> String {
    let Some(lead) = g.files.first() else {
        return String::new();
    };
    std::path::Path::new(&lead.name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(&lead.name)
        .to_string()
}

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

        // 44 px 在真实图片上只能看出色块；放大到 52（行高 56，仍留 2 px 呼吸）。
        // 原型 `.gthumb` 本身没有内框；选中态由整行的 inset 主色环表达，缩略图不再描边。
        let mut thumb = div()
            .w(px(control::GROUP_THUMB))
            .h(px(control::GROUP_THUMB))
            .flex_shrink_0()
            .rounded(px(6.))
            .overflow_hidden()
            .relative()
            .bg(t.muted)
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
                        thumb =
                            thumb.child(img(src).w_full().h_full().object_fit(ObjectFit::Cover));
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

        // 原型 `.gthumb .cnt`：右下角的组内文件数角标——直角圆角（3 px）、白字、半透明黑底，
        // 和文件卡右上角的序号标是同一套数字角标。
        thumb = thumb.child(
            div()
                .absolute()
                .right(px(2.))
                .bottom(px(2.))
                .h(px(14.))
                .min_w(px(14.))
                .px(px(3.))
                .rounded(px(3.))
                .bg(gpui::rgba(0x0000009e))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(9.))
                .text_color(gpui::white())
                .child(SharedString::from(g.files.len().to_string())),
        );

        let name = group_title(&g);
        let tip = g.files.first().map(full_path).unwrap_or_else(|| name.clone());
        let row = GroupRow::new(("group", group_ix), name.clone())
            .thumb(thumb)
            .title(name)
            .title_size(control::GROUP_NAME_FS)
            // 原型 `.gmeta`：`6 个副本 · JPG · D:\Photos\2023\川西`，目录给完整路径，
            // 放不下由 `truncate` 省略，悬停给整行路径。
            .tip(tip)
            .meta(tf(
                "{} 个副本 · {} · {}",
                &[
                    &g.files.len(),
                    &ext_of(&g),
                    &g.files.first().map(|f| f.dir.clone()).unwrap_or_default(),
                ],
            ))
            // 原型 `.gsize`：12 px 单行数字（没有第二行小字），与组名分列两侧。
            .trailing(
                div()
                    .flex_shrink_0()
                    .text_size(px(control::GROUP_SIZE_FS))
                    .line_height(px(control::GROUP_ROW_H - 16.))
                    .text_color(t.muted_foreground)
                    .child(human(g.wasted())),
            )
            .selected(selected)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.select_pos(pos, cx);
            }))
            .on_right_click(cx.listener(move |this, e: &MouseUpEvent, _, cx| {
                if let Some(f) = this
                    .groups
                    .get(group_ix)
                    .and_then(|g| g.files.first())
                    .map(|f| f.path.clone())
                {
                    this.open_ctx_menu(f, f32::from(e.position.x), f32::from(e.position.y), cx);
                }
            }));
        // 原型组行没有「候选」角标：候选组仍然照常列出，标在卡片角标上就够了。
        row.into_any_element()
    }
}
