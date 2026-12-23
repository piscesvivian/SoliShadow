//! 左栏前两张卡：索引状态（五行键值 + 口径说明）与「删除之后再扫一次」。

use gpui_kit::component::v_flex;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::i18n::t as tr;
use crate::i18n::tf;
use crate::state::*;

use super::util::note_block;

impl AppState {
    /// 索引状态：五行键值 + 一句口径说明；卡头右侧是版本 / 健康徽标。
    pub(super) fn cache_index(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let st = self.stats;
        let idx = &self.index_stat;
        // 命中率只有一个口径：**本轮命中 / 本轮候选**。索引自己的条数是磁盘现状
        // （重启后也有值），拿它当分母会算出"0.0%（0 / 620809）"，与本轮命中 0
        // 说的是两件事，看起来就像缓存被清空了。
        let denom = st.candidates.max(st.cache_hits);
        let rate = if denom > 0 {
            format!(
                "{:.1}%（{} / {}）",
                st.cache_hits as f64 * 100. / denom as f64,
                st.cache_hits,
                denom
            )
        } else {
            "—".to_string()
        };
        let rows = v_flex()
            .w_full()
            .gap_4()
            .child(KvRow::measured(
                "kv-index-file",
                "索引文件",
                idx.path.display().to_string(),
            ))
            .child(KvRow::measured(
                "kv-index-entries",
                "已索引文件",
                idx.entries.to_string(),
            ))
            .child(KvRow::measured(
                "kv-index-hits",
                "本轮命中",
                st.cache_hits.to_string(),
            ))
            .child(KvRow::measured(
                "kv-index-size",
                "索引大小",
                if idx.bytes > 0 {
                    human(idx.bytes)
                } else {
                    "—".to_string()
                },
            ))
            .child(KvRow::measured("kv-index-rate", "命中率", rate));
        Card::with_id("head-index", "索引状态")
            .right(
                StatusTag::new(tr("v3 · 健康"))
                    .font(11.)
                    .pad(7., 0.)
                    .radius(3.)
                    .height(20.),
            )
            .child(
                v_flex()
                    .w_full()
                    .gap_0()
                    .child(rows)
                    .child(note_block(
                        cx,
                        "index-note",
                        tr("索引只存“这个文件当时的内容哈希”，不存文件内容、不上传、不联网。删掉索引文件等于回到冷扫，不影响任何原文件。"),
                    )),
            )
            .into_any_element()
    }

    /// 删除之后再扫一次：用最近一条删除记录讲清"为什么不用重读"。
    /// 还原入口放在卡头右侧（原型没有这一块，但它必须有个能点到的地方）。
    pub(super) fn cache_rescan(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let last = crate::ops::last();
        let read = self.stats.prefix_bytes + self.stats.full_bytes;
        let cold = read + self.stats.cache_bytes;
        let mut card = Card::with_id("head-rescan", "删除之后再扫一次");
        if last.is_some() {
            card = card.right(
                div()
                    .id("restore-last-op")
                    .test_support()
                    .text_size(px(12.))
                    .line_height(relative(1.45))
                    .text_color(t.primary)
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| this.restore_last_op(cx)))
                    .child(tr("从回收站还原这批")),
            );
        }
        let para = |id: &'static str, color: Hsla, text: String| {
            div()
                .id(id)
                .test_support()
                .w_full()
                .text_size(px(12.))
                .line_height(relative(1.7))
                .text_color(color)
                .child(text)
        };
        let body = match &last {
            Some(rec) => v_flex()
                .id("rescan-body")
                .test_support()
                .w_full()
                .gap_0()
                .child(para(
                    "rescan-p1",
                    t.muted_foreground,
                    tf(
                        "上一次清掉了 {} 个重复文件。这些条目在索引里被标记为已删除，剩下的文件大小 / 修改时间 / 文件 ID 都没变，所以：",
                        &[&rec.count],
                    ),
                ))
                .child(
                    para(
                        "rescan-p2",
                        t.foreground,
                        tf(
                            "枚举 {} 个文件 → 命中 {} 个候选 → 读图 {} → 结论：{} 组重复",
                            &[
                                &self.stats.files_seen,
                                &self.stats.cache_hits,
                                &human(read),
                                &self.groups.len(),
                            ],
                        ),
                    )
                    .mt_2(),
                )
                .child(
                    para(
                        "rescan-p3",
                        t.muted_foreground,
                        tf(
                            "只有新增、被改过、以及上次没算过全量哈希的文件需要重读：这三种情况索引都帮不上忙，只能老老实实读盘；没有缓存时这一轮要重读 {}。",
                            &[&human(cold)],
                        ),
                    )
                    .mt_2(),
                ),
            None => v_flex()
                .id("rescan-body")
                .test_support()
                .w_full()
                .child(para(
                    "rescan-p1",
                    t.muted_foreground,
                    tr("还没有删除过文件。任何删除都只进回收站，并在这里留一条可还原的记录：删完再扫，没动过的文件不会再读一遍。")
                        .to_string(),
                )),
        };
        card.child(body).into_any_element()
    }
}
