//! 右栏两张卡：这次扫描省了多少（键值 + 读盘对比条）与缓存策略（开关 + 入口）。

use gpui_kit::component::button::Button;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::i18n::t as tr;
use crate::i18n::tf;
use crate::state::*;

use super::util::{bar_row, note_block};

impl AppState {
    /// 这次扫描省了多少：三行键值 + 冷扫/带缓存的读盘对比条。
    pub(super) fn cache_saving(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let st = self.stats;
        let denom = st.candidates.max(st.cache_hits);
        let pct = if denom > 0 {
            st.cache_hits as f64 * 100. / denom as f64
        } else {
            0.
        };
        let read = st.prefix_bytes + st.full_bytes;
        let cold = read + st.cache_bytes;
        let rows = v_flex()
            .w_full()
            .gap_4()
            .child(KvRow::measured(
                "kv-saving-hits",
                "命中缓存",
                format!("{} / {}", st.cache_hits, denom),
            ))
            .child(KvRow::measured(
                "kv-saving-bytes",
                "免读字节",
                human(st.cache_bytes),
            ))
            .child(KvRow::measured(
                "kv-saving-read",
                "实际读盘",
                human(read),
            ));
        let bars = v_flex()
            .w_full()
            .gap_2()
            .mt(px(8.))
            .child(bar_row(
                cx,
                "bar-cold",
                "冷扫",
                1.,
                human(cold),
                t.warn,
            ))
            .child(bar_row(
                cx,
                "bar-warm",
                "带缓存",
                if cold > 0 {
                    read as f32 / cold as f32
                } else {
                    0.
                },
                human(read),
                t.primary,
            ));
        Card::with_id("head-saving", "这次扫描省了多少")
            .right(head_note(cx, tf("命中 {}%", &[&format!("{pct:.1}")])))
            .child(
                v_flex()
                    .w_full()
                    .gap_0()
                    .child(rows)
                    .child(bars)
                    .child(note_block(
                        cx,
                        "saving-note",
                        tr("免读字节只记真没读的那部分：采样档 = 窗口长度 × 命中数，全量档 = 文件大小。第二次扫同一批文件，成本主要是枚举（文件表），不是读图。"),
                    )),
            )
            .into_any_element()
    }

    /// 缓存策略：三条与缓存直接相关的开关 + 三个入口（清理 / 重建 / 缩略图）。
    pub(super) fn cache_policy(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let rows = v_flex()
            .w_full()
            .gap_0()
            .child(
                FieldRow::switch("cache-row-0", tr("使用索引缓存"))
                    .sub(tr("关掉就每次都重读全盘 —— 只在怀疑索引算错时用"))
                    .control(clickable(
                        "cache-use-index",
                        Switch::new("cache-use-index-switch")
                            .checked(self.use_index)
                            .on_click(cx.listener(|this, on: &bool, _, cx| {
                                this.set_use_index(*on, cx);
                            })),
                    )),
            )
            .child(
                FieldRow::switch("cache-row-1", tr("NTFS 直读枚举"))
                    .sub(tr("直接读文件表枚举；拿不到卷句柄时自动回退目录遍历"))
                    .control(clickable(
                        "cache-use-mft",
                        Switch::new("cache-use-mft-switch")
                            .checked(self.use_mft)
                            .on_click(cx.listener(|this, on: &bool, _, cx| {
                                this.set_use_mft(*on, cx);
                            })),
                    )),
            )
            .child(
                FieldRow::switch("cache-row-2", tr("慢盘自动降级"))
                    .sub(tr("预计超过 30 分钟改用采样确认"))
                    .control(clickable(
                        "cache-slow-auto",
                        Switch::new("cache-slow-auto-switch")
                            .checked(self.slow_auto)
                            .on_click(cx.listener(|this, on: &bool, _, cx| {
                                this.set_slow_auto(*on, cx);
                            })),
                    )),
            );
        let actions = h_flex()
            .w_full()
            .mt_3()
            .gap(px(8.))
            .flex_wrap()
            .items_center()
            // 原型 `.btn.sm` 是 26 高；组件库 Small 档固定 24，所以在样式层补到 26。
            .child(clickable(
                "cache-clean",
                Button::new("cache-clean-btn")
                    .label(tr("清理缓存…"))
                    .small()
                    .h(px(26.))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.confirm_clear_index = true;
                        cx.notify();
                    })),
            ))
            .child(clickable(
                "rebuild-index",
                Button::new("rebuild-index-btn")
                    .label(tr("重建索引"))
                    .small()
                    .h(px(26.))
                    .on_click(cx.listener(|this, _, _, cx| this.rebuild_index(cx))),
            ))
            .child(clickable(
                "clear-thumbs",
                Button::new("clear-thumbs-btn")
                    .label(tr("清空缩略图"))
                    .small()
                    .h(px(26.))
                    .on_click(cx.listener(|this, _, _, cx| this.clear_thumbs(cx))),
            ));
        Card::with_id("head-policy", "缓存策略")
            .child(
                v_flex()
                    .w_full()
                    .gap_0()
                    .child(rows)
                    .child(actions)
                    .child(
                        div()
                            .id("policy-note")
                            .test_support()
                            .mt_1()
                            .text_size(px(11.))
                            .line_height(relative(1.5))
                            .text_color(t.muted_foreground)
                            .child(tr("重建 = 删除全部条目后冷扫一次。清理只删条目，不动任何原文件。")),
                    ),
            )
            .into_any_element()
    }
}
