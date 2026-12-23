//! 设置页骨架：外观（主题 + 预览）、语言、版本信息。
//!
//! 布局照原型 `#view-settings`：左栏两张卡（外观 / 语言）、右栏一张（版本信息），
//! 卡间距 12、栏间距 24、右栏 320。这里不放扫描配置 —— 改这里不该让已有结果过期。

use gpui_kit::component::v_flex;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::state::*;

impl AppState {
    pub(crate) fn render_settings(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let left = v_flex()
            .w_full()
            .gap_3()
            .child(meter("card-look", self.look_card(cx)))
            .child(meter("card-lang", self.lang_card(cx)));
        PageShell::columns(self.page_head(cx, None), "settings-body")
            .main(left)
            .side(meter("card-version", self.version_card(cx)))
            .into_any_element()
    }
}
