//! 左栏上半：四段台账（每段独立计时、独立进度条）。
//!
//! 行结构照原型 `.stg`：序号圆点 + 名称 + 方法标签 + 计数 + 细节 + 3 px 条。
//! 计算口径（原型值）：行高 = 8+8 内边距 + 20 首行 + 8 间距 + 16 细行 + 8 间距 + 3 = 71。

use gpui_kit::component::progress::Progress;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::i18n::t as tr;
use crate::i18n::tf;
use crate::state::*;
use solishadow_core::{EnumMethod, Stage};
impl AppState {
    pub(super) fn progress_ledger(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let stage_ix = self.stage.map(stage_index);
        // 这一轮真正用的前缀窗口：用户选的档位（默认 8 KiB），没选才按介质自动。
        // 界面必须如实显示，否则用户会拿"64 KB"去质疑一个 8 KB 的结论。
        let window = if self.stats.prefix_len > 0 {
            format!("{} KB", self.stats.prefix_len / 1024)
        } else {
            tr("前缀窗口").to_string()
        };
        // (方法标签, 这一段的说明)：与原型 `.stg-tag` / `.stg-sub` 一一对应。
        // 枚举方式必须读本轮真实值：直读文件表与目录遍历是两条路，写死 `MFT`
        // 会让回退到目录遍历的那一轮也自称走了 MFT。
        // 第 1 段还在跑时内核尚未回报走了哪条（要拿过卷句柄才知道），
        // 这时写「待定」，避免先谎报 MFT、枚举结束再跳成目录遍历。
        let (enum_tag, enum_note): (String, SharedString) =
            if self.scanning && self.devices.is_empty() {
                (
                    tr("待定").to_string(),
                    tr("先试 NTFS 直读，拿不到卷句柄就回退目录遍历"),
                )
            } else {
                match self.stats.enum_method {
                    EnumMethod::Mft => (
                        "MFT".to_string(),
                        tr("FSCTL_ENUM_USN_DATA · 直读文件表，不走目录遍历"),
                    ),
                    EnumMethod::Walk => (
                        tr("目录遍历").to_string(),
                        tr("逐目录读元数据 · 拿不到卷句柄时的回退路径"),
                    ),
                }
            };
        let meta: [(String, SharedString); 4] = [
            (enum_tag, enum_note),
            (window, tr("单次顺序读 · 读满窗口即止，不多读一个字节")),
            (
                "BLAKE3".to_string(),
                tr("从文件头读到尾，按物理位置排序 · 命中索引则不读"),
            ),
            (
                tr("抽检").to_string(),
                tr("只对即将删除的文件逐字节复核（可选档）"),
            ),
        ];
        let ledger_hint = head_note(cx, tr("每段独立计时，慢盘上不做「一根条走到底」"));
        let mut rows = v_flex().w_full().gap_0p5();
        for (ix, stage) in [Stage::Enumerate, Stage::Prefix, Stage::Full, Stage::Verify]
            .iter()
            .enumerate()
        {
            let on = stage_ix == Some(ix);
            let done = matches!(stage_ix, Some(cur) if cur > ix)
                || (stage_ix.is_none() && self.ever_scanned);
            let (idx_fg, idx_border, idx_bg) = if done {
                (t.primary_fg, t.success, t.success)
            } else if on {
                (t.primary, t.primary, t.background)
            } else {
                (t.muted_foreground, t.border_strong, t.background)
            };
            let frac = self.stage_fraction(ix);
            let counts = if self.stage_total[ix] > 0 {
                format!(
                    "{:.0}% · {}",
                    frac * 100.,
                    tf(
                        "{} / {} 个文件",
                        &[&self.stage_done[ix], &self.stage_total[ix]]
                    )
                )
            } else if self.stage_done[ix] > 0 {
                tf("{} 个文件", &[&self.stage_done[ix]])
            } else {
                "—".to_string()
            };
            let detail = if on && !self.stage_detail.is_empty() {
                self.stage_detail.clone()
            } else {
                meta[ix].1.to_string()
            };
            rows = rows.child(
                v_flex()
                    .id(("stage-row", ix))
                    .test_support()
                    .w_full()
                    .min_w_0()
                    .gap_2()
                    .p_2()
                    .rounded(px(6.))
                    .when(on, |el| el.bg(t.muted))
                    .child(
                        h_flex()
                            .w_full()
                            .min_w_0()
                            .gap_2()
                            .items_center()
                            .child(
                                div()
                                    .size(px(20.))
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded_full()
                                    .border_1()
                                    .border_color(idx_border)
                                    .bg(idx_bg)
                                    .text_size(px(10.))
                                    .text_color(idx_fg)
                                    .child(format!("{}", ix + 1)),
                            )
                            .child(
                                h_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_2()
                                    .items_center()
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .text_size(px(13.))
                                            .line_height(relative(1.45))
                                            .when(on, |el| el.font_weight(FontWeight::SEMIBOLD))
                                            .child(tr(stage.label())),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .h(px(18.))
                                            .px(px(6.))
                                            .flex()
                                            .items_center()
                                            .rounded(px(99.))
                                            .border_1()
                                            .border_color(t.border_strong)
                                            .text_size(px(11.))
                                            .text_color(t.muted_foreground)
                                            .child(meta[ix].0.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(px(12.))
                                    .line_height(relative(1.45))
                                    .text_color(t.muted_foreground)
                                    .child(counts),
                            ),
                    )
                    .child(
                        div()
                            .id(("stage-sub", ix))
                            .test_support()
                            .min_w_0()
                            .truncate()
                            .text_size(px(11.))
                            .line_height(relative(1.45))
                            .text_color(t.muted_foreground)
                            .child(detail),
                    )
                    .child(meter(
                        ("stage-bar", ix),
                        Progress::new(("stage-progress", ix))
                            .value(frac * 100.)
                            .h(px(3.)),
                    )),
            );
        }
        let card = Card::with_id("stage-head", "阶段")
            .body_pad(4., 16., 8., 16.)
            .right(ledger_hint)
            .child(rows);
        div()
            .id("stage-card")
            .test_support()
            .w_full()
            .child(card)
            .into_any_element()
    }
}
