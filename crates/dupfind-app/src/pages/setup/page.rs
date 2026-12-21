//! 扫描设置页：页头芯片 + 六张卡片（位置 / 选项 / 更多 / 保护区 / 开销 / 开始）。

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::i18n::t as tr;
use crate::state::*;

impl AppState {
    pub(crate) fn render_setup(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let chip = if self.roots.is_empty() {
            Some("还没有结果：选定位置与确认级别后开扫".to_string())
        } else {
            Some(format!(
                "{} 个位置 · 最小 {} · {}",
                self.roots.len(),
                human(self.min_size),
                tr(self.confirm.label())
            ))
        };

        PageShell::columns(self.page_head(cx, chip), "setup-body")
            .main(meter("card-roots", self.setup_roots(cx)))
            .main(meter("card-opts", self.setup_options(cx)))
            .main(meter("card-more", self.setup_more(cx)))
            .side(meter("card-est", self.setup_estimate(cx)))
            .side(meter("card-start", self.setup_start(cx)))
            .into_any_element()
    }
}
