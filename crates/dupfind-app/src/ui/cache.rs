//! cache 页。布局几何统一来自 `ui::layout::Layout`，这里只写内容。

use super::*;

impl AppState {
    pub(crate) fn render_cache(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let mut left = self.card(cx, "本轮扫描");
        left = left
            .child(kv(cx, "扫描文件", self.stats.files_seen.to_string()))
            .child(kv(cx, "参与比对", self.stats.candidates.to_string()))
            .child(kv(
                cx,
                "读到的字节",
                human(self.stats.prefix_bytes + self.stats.full_bytes),
            ))
            .child(kv(cx, "重复组", self.groups.len().to_string()))
            .child(kv(cx, "可释放", human(self.stats.wasted_bytes)))
            .child(kv(cx, "缓存命中", self.stats.cache_hits.to_string()));

        let mut right = self.card(cx, "索引缓存");
        let idx = &self.index_stat;
        let total_full = self.stats.full_bytes + self.stats.cache_hits;
        let hit_pct = if total_full > 0 {
            format!(
                "{:.0}%（{} / {} 个文件）",
                self.stats.cache_hits as f64 * 100. / total_full as f64,
                self.stats.cache_hits,
                total_full
            )
        } else {
            "—".to_string()
        };
        right = right
            .child(kv(cx, "索引条目", idx.entries.to_string()))
            .child(kv(cx, "本轮命中", self.stats.cache_hits.to_string()))
            .child(kv(cx, "命中率", hit_pct))
            .child(kv(
                cx,
                "索引文件",
                if idx.bytes > 0 {
                    human(idx.bytes)
                } else {
                    "—".to_string()
                },
            ))
            .child(kv(
                cx,
                "位置",
                idx.path.to_string_lossy().to_string(),
            ))
            .child(
                div()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child(
                        "按 (路径, 大小, mtime) 记账：文件没动过就直接复用全量 BLAKE3，\
                         删完再扫不必重读；改过一个字节就自动重算。",
                    ),
            )
            .child(
                Button::new("clear-index")
                    .label(tr("清空索引"))
                    .on_click(cx.listener(|this, _, _, cx| this.clear_index(cx))),
            )
            .child(div().h(px(1.)).w_full().bg(t.border))
            .child(kv(cx, "已生成缩略图", self.thumbs.len().to_string()))
            .child(kv(
                cx,
                "缩略图占用",
                human(crate::thumbs::disk_usage()),
            ))
            .child(
                div()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child(tr("列表与对比只读 320px 缩略图，原图最多同时驻留一张；缩略图可随时清空重建。")),
            )
            .child(
                Button::new("clear-thumbs")
                    .label(tr("清空缩略图"))
                    .on_click(cx.listener(|this, _, _, cx| this.clear_thumbs(cx))),
            );

        let l = Layout::with_nav(self.frame.0, self.frame.1, self.nav_w());
        v_flex()
            .size_full()
            .min_h_0()
            .min_w_0()
            .child(self.page_head(cx, None))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_start()
                    .gap_4()
                    .px_6()
                    .pb_6()
                    .child(
                        div()
                            .w(px(l.main_w))
                            .flex_shrink_0()
                            .child(left),
                    )
                    .child(div().w(px(l.side_w)).flex_shrink_0().child(right)),
            )
            .into_any_element()
}}
