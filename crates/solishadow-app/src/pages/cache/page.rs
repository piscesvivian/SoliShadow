//! 缓存与索引页骨架：左栏三张卡（索引 / 删除后再扫 / 命中与失效）、
//! 右栏两张（省下的读盘 / 缓存策略）。
//!
//! 布局照原型 `#view-cache`：卡间距 12、栏间距 24、右栏 320；
//! 行距与字号都用原型 token（`est` 行 19 高、`tri` 行上下 6、`bar-cmp` 轨道 8）。
//! 卡片内容按栏目拆到 `index` / `miss` / `saving`，两个重复小件在 `util`。

use gpui_kit::component::v_flex;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::i18n::tf;
use crate::state::*;

impl AppState {
    pub(crate) fn render_cache(&mut self, cx: &mut Context<Self>) -> AnyElement {
        // 页头第三行：索引覆盖多少、这轮命中多少（原型 `.cfg-note`）。
        let note = tf(
            "索引覆盖 {} 个文件 · 本轮命中 {} 个候选",
            &[&self.index_stat.entries, &self.stats.cache_hits],
        );
        let left = v_flex()
            .w_full()
            .gap_3()
            .child(meter("card-index", self.cache_index(cx)))
            .child(meter("card-rescan", self.cache_rescan(cx)))
            .child(meter("card-miss", self.cache_miss(cx)));
        let right = v_flex()
            .w_full()
            .gap_3()
            .child(meter("card-saving", self.cache_saving(cx)))
            .child(meter("card-policy", self.cache_policy(cx)));
        let mut shell = PageShell::columns(self.page_head(cx, Some(note)), "cache-body")
            .main(left)
            .side(right);
        // 清理 / 重建 / 还原的结果都落在这句横幅上：以前只写进结果页的 chip，
        // 在缓存页点完「清理缓存…」看不到任何反馈。
        if let Some(msg) = self.banner.clone() {
            shell = shell.rows([NoticeBar::new("cache-notice", msg).tone(NoticeTone::Neutral)]);
        }
        shell.into_any_element()
    }
}
