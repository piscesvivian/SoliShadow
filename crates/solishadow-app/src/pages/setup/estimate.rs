//! 右栏：预计开销与开始扫描。两块盘的耗时按同一份字节量分别除速率。

use gpui_kit::component::v_flex;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::i18n::t as tr;
use crate::i18n::tf;
use crate::state::*;
use solishadow_core::Confirm;

use super::util::{group_digits, media_rate, media_title};
impl AppState {
    pub(super) fn setup_estimate(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let plans = self.media_plans();
        let st = self.stats;
        let media = self
            .devices
            .first()
            .map(|d| d.media)
            .or_else(|| plans.first().map(|p| p.media))
            .unwrap_or_default();
        let prefix_len = if self.prefix_len > 0 {
            self.prefix_len
        } else {
            plans.first().map(|p| p.prefix_len).unwrap_or(64 * 1024)
        };
        // 上一轮的读取量只在窗口没变时可复用；换了窗口就按候选数 × 新窗口重算，
        // 否则用户切档后看到的还是旧窗口的账。
        let prefix = if st.prefix_bytes > 0 && st.prefix_len as usize == prefix_len {
            st.prefix_bytes
        } else {
            st.candidates * prefix_len as u64
        };
        let full = if self.confirm == Confirm::Sample {
            0
        } else {
            st.full_bytes
        };
        // 两块盘的耗时按同一份字节量分别除速率：快慢差 20 倍，只有分开报才看得懂。
        let mine = human_duration(std::time::Duration::from_secs_f64(
            ((prefix + full) as f64 / media_rate(media)).max(1.),
        ));
        let usb = human_duration(std::time::Duration::from_secs_f64(
            ((prefix + full) as f64 / 32.0e6).max(1.),
        ));
        let mut rows = v_flex().w_full().gap_4();
        let empty = st.files_seen == 0;
        let value = |n: u64| {
            if empty {
                "—".to_string()
            } else {
                human(n)
            }
        };
        rows = rows
            .child(KvRow::measured("kv-candidates",
                "候选文件",
                if empty {
                    "—".to_string()
                } else {
                    tf("约 {}", &[&group_digits(st.candidates)])
                },
            ))
            .child(KvRow::measured("kv-prefix",
                "前缀读取",
                value(prefix),
            ))
            .child(KvRow::measured("kv-full",
                "全量读取",
                if empty {
                    "—".to_string()
                } else if self.confirm == Confirm::Sample {
                    tr("—（跳过）").to_string()
                } else {
                    human(full)
                },
            ))
            .child(KvRow::measured("kv-media",
                media_title(media),
                if empty { "—".to_string() } else { tf("约 {}", &[&mine]) },
            ));
        // 参考行只在"这块盘明显不是 USB 2.0"时才有意义：本机两块盘同为 USB 2.0 时，
        // 两行会并排报同一个数（还都把标题挤成 "USB 2.0 re…"），看起来像重复计数。
        let rate = media_rate(media);
        let show_ref = (rate - 32.0e6).abs() / 32.0e6 > 0.10;
        if show_ref {
            rows = rows.child(KvRow::measured("kv-usb",
                "USB 2.0 参考",
                if empty { "—".to_string() } else { tf("约 {}", &[&usb]) },
            ));
        }
        // 说明随确认级别换口径（与原型 CONF_PRESET 同义）。
        let note = if empty {
            tr("扫描一次后，这里按上一轮的真实字节量给出两块盘的预计耗时。")
        } else {
            match self.confirm {
                Confirm::Sample => tr("只读前缀，最快。结果里会标注“采样确认”，适合先看一眼再决定要不要补跑。"),
                Confirm::Full if show_ref => tr("从前缀续算到文件尾，不重读。同一份数据在两块盘上差 20 倍，所以分开报。"),
                Confirm::Full => tr("从前缀续算到文件尾，不重读。这块盘本身就是 USB 2.0，只报一遍。"),
                Confirm::Byte => tr("对“即将删除”的文件再逐字节比一次，零误删，代价是再读一遍盘。"),
            }
        };
        let est = Card::with_id("head-est", "预计开销").child(
            v_flex()
                .w_full()
                .gap_0()
                .child(rows)
                .child(
                    div()
                        .id("est-note")
                        .test_support()
                        .mt_1()
                        .pt_3()
                        .border_t_1()
                        .border_color(t.border)
                        .text_xs()
                        .line_height(relative(1.6))
                        .text_color(t.muted_foreground)
                        .child(note),
                ),
        );
        est.into_any_element()
    }
}

impl AppState {
    pub(super) fn setup_start(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let start_disabled = self.roots.is_empty() || self.scanning;
        let start = Card::plain()
            .child(
                v_flex()
                    .w_full()
                    .gap_3()
                    .child(
                        div()
                            .id("start-scan-btn")
                            .test_support()
                            .w_full()
                            .h(px(36.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(6.))
                            .bg(t.primary)
                            .text_color(t.primary_fg)
                            .text_size(px(15.))
                            .line_height(relative(1.45))
                            .font_weight(FontWeight::SEMIBOLD)
                            .when(start_disabled, |s| s.opacity(0.45))
                            .when(!start_disabled, |s| {
                                s.cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| this.start_scan(cx)))
                            })
                            .child(tr("开始扫描")),
                    )
                    .child(
                        div()
                            .id("start-caption")
                            .test_support()
                            .text_xs()
                            .line_height(relative(1.45))
                            .text_center()
                            .text_color(t.muted_foreground)
                            .child(tr("扫描不影响文件，任何删除都只进回收站")),
                    ),
            );
        start.into_any_element()
    }
}
