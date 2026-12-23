//! 左栏第三张卡：命中与失效（三列明细：数值 / 口径 / 说明）。

use gpui_kit as gpui;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::i18n::t as tr;
use crate::i18n::tf;
use crate::state::*;

impl AppState {
    /// 六行明细：索引条目 / 缓存命中 / 需要重读 / 读取失败 / 缩略图 / 跳过，
    /// 最后一行不带分隔线（原型 `.tri:last-child`）。
    pub(super) fn cache_miss(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let st = self.stats;
        let denom = st.candidates.max(st.cache_hits);
        let miss = denom.saturating_sub(st.cache_hits);
        let rate = if denom > 0 {
            tf(
                "缓存可用 {}%",
                &[&format!("{:.1}", st.cache_hits as f64 * 100. / denom as f64)],
            )
        } else {
            tr("缓存可用 —").to_string()
        };
        let rows: Vec<(String, &'static str, String)> = vec![
            (
                self.index_stat.entries.to_string(),
                "索引条目",
                tr("路径 / 大小 / 修改时间 / 哈希").to_string(),
            ),
            (
                st.cache_hits.to_string(),
                "缓存命中",
                tr("直接复用全量哈希").to_string(),
            ),
            (miss.to_string(), "需要重读", tr("新增或内容变过").to_string()),
            (
                st.read_errors.to_string(),
                "读取失败",
                tr("结果页有清单").to_string(),
            ),
            (
                self.thumbs.len().to_string(),
                "缩略图",
                format!("{} {}", tr("占用"), human(crate::thumbs::disk_usage())),
            ),
            (
                st.skipped_nonimage.to_string(),
                "跳过（非图片）",
                tr("只比对图片时不计").to_string(),
            ),
        ];
        let mut list = v_flex().w_full().gap_0();
        let n = rows.len();
        for (ix, (num, key, desc)) in rows.into_iter().enumerate() {
            list = list.child(
                h_flex()
                    .id(("tri", ix))
                    .test_support()
                    .w_full()
                    .min_w_0()
                    .items_baseline()
                    .gap(px(8.))
                    .py(px(6.))
                    .when(ix + 1 < n, |s| s.border_b_1().border_color(t.border))
                    .child(
                        div()
                            .id(("tri-n", ix))
                            .test_support()
                            .w(px(96.))
                            .flex_shrink_0()
                            .text_align(gpui::TextAlign::Right)
                            .text_size(px(12.))
                            .line_height(relative(1.45))
                            .text_color(t.foreground)
                            .child(num),
                    )
                    .child(
                        div()
                            .id(("tri-k", ix))
                            .test_support()
                            .w(px(210.))
                            .flex_shrink_0()
                            .text_size(px(12.))
                            .line_height(relative(1.45))
                            .text_color(t.muted_foreground)
                            .child(tr(key)),
                    )
                    .child(
                        div()
                            .id(("tri-d", ix))
                            .test_support()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(12.))
                            .line_height(relative(1.45))
                            .text_color(t.muted_foreground)
                            .child(desc),
                    ),
            );
        }
        Card::with_id("head-miss", "命中与失效")
            .right(head_note(cx, rate))
            .child(list)
            .into_any_element()
    }
}
