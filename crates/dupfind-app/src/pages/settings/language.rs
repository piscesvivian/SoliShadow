//! 语言卡：界面语言（中文 / English）+ 一句说明。

use gpui_kit::component::v_flex;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::i18n::t as tr;
use crate::state::*;

use super::util::{note_small, seg_slot};

impl AppState {
    pub(super) fn lang_card(&mut self, cx: &mut Context<Self>) -> AnyElement {
        Card::with_id("head-lang", "语言")
            .right(head_note(cx, tr("立即生效")))
            .child(
                v_flex()
                    .w_full()
                    .gap_0()
                    .child(self.lang_row(cx))
                    .child(note_small(
                        cx,
                        "lang-note",
                        tr("只换界面文案，不动文件名、路径与扫描结果。"),
                    )),
            )
            .into_any_element()
    }

    fn lang_row(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let selected = usize::from(self.prefs.en);
        let items: Vec<(ElementId, SharedString)> = vec![
            ("pref-lang-zh", "中文"),
            ("pref-lang-en", "English"),
        ]
        .into_iter()
        .map(|(id, label)| (ElementId::from(id), tr(label)))
        .collect();
        let lang_entity = cx.entity();
        let seg = Segmented::new("pref-lang-seg", items, selected)
            .fill()
            .height(26.)
            .on_select(move |ix, _, cx| {
                lang_entity.update(cx, |this, cx| this.set_en(ix == 1, cx));
            })
            .into_any_element();
        FieldRow::label("lang-row", tr("界面语言"))
            .control(seg_slot("lang-seg", seg))
            .into_any_element()
    }
}
