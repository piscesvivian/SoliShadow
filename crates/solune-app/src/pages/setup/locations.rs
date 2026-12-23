//! 扫描位置：拖放区与位置列表（介质、文件数、读取速率）。

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::i18n::t as tr;
use crate::i18n::tf;
use crate::state::*;

use super::util::{group_digits, media_label, media_rate_label};
impl AppState {
    pub(super) fn setup_roots(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        // 卡头右上照原型报规模：位置数 + 已知文件数（上一轮统计，未知就不编）。
        let known_files: u64 = self
            .roots
            .iter()
            .filter_map(|r| self.device_stat(r))
            .map(|d| d.files)
            .sum();
        let roots_hint = if known_files > 0 {
            tf(
                "{} 个位置 · {} 个文件",
                &[&self.roots.len(), &group_digits(known_files)],
            )
        } else {
            tf("{} 个位置", &[&self.roots.len()])
        };
        let roots_note = head_note(cx, roots_hint);
        let mut roots_card = Card::with_id("head-roots", "扫描位置").right(roots_note);

        let plans = self.media_plans();
        // 原型 loc-list：行间 2 px，行本身白底 + hover 提亮，内容缩进在卡身内边距里。
        let mut locs = v_flex().w_full().gap_0p5();
        for (ix, root) in self.roots.iter().enumerate() {
            let full = root.to_string_lossy().to_string();
            let plan = plans.get(ix);
            let stat = self.device_stat(root).cloned();
            let files = stat.as_ref().map(|d| d.files);
            let media = stat
                .as_ref()
                .map(|d| d.media)
                .or_else(|| plan.map(|p| p.media));
            let indexed = if stat.is_some() {
                "已索引"
            } else {
                "未索引"
            };
            // 元信息拆两段：文件数用 faint（原型 `.loc-meta`），介质与速率按快慢着色。
            let mut meta = h_flex()
                .min_w_0()
                .gap_0()
                .text_xs()
                .line_height(relative(1.45))
                .text_color(t.faint);
            match (files, media) {
                (Some(n), Some(m)) => {
                    meta = meta
                        .child(tf("{} 个文件 · ", &[&group_digits(n)]))
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_color(if m.is_slow() { t.warn } else { t.success })
                                .child(tf(
                                    "{} · 读取约 {}",
                                    &[&media_label(m), &media_rate_label(m)],
                                )),
                        );
                }
                (None, Some(m)) => {
                    meta = meta.child(tf(
                        "尚未扫描 · {} · 读取约 {}",
                        &[&media_label(m), &media_rate_label(m)],
                    ));
                }
                _ => {
                    meta = meta.child(tr("介质未知").to_string());
                }
            }
            let on = self.protected.contains(root);
            // 未保护 = 开锁图标 + 灰色；保护 = 闭锁图标 + 主色 + primary-soft 底。
            // 原型两种状态靠同一个锁形按钮的开启态区分，这里再把图标开合也一起换掉：
            // 只差一层 10% 透明底在浅色主题里几乎看不出来。
            let lock_icon = if on {
                gpui_kit::assets::IconName::Lock
            } else {
                gpui_kit::assets::IconName::LockOpen
            };
            // 图标色必须显式给：`Icon` 只在没有自己的颜色时才回落到继承的文字色，
            // 而按钮的 ghost 态会把文字色压到 muted，两态就分不出来了。
            let lock_fg = if on { t.primary } else { t.muted_foreground };
            let mut lock = Button::new(("loc-lock-btn", ix))
                .small()
                .ghost()
                .w(px(30.))
                .h(px(28.))
                .p_0()
                .rounded(px(4.))
                .text_color(lock_fg)
                .tooltip(tr(if on {
                    "取消保护此位置"
                } else {
                    "保护此位置"
                }))
                .toggled(on)
                .child(Icon::new(lock_icon).with_size(px(15.)).text_color(lock_fg))
                .on_click(cx.listener({
                    let root = root.clone();
                    move |this, _, _, cx| this.protect_dir(root.clone(), cx)
                }));
            if on {
                lock = lock.bg(t.primary_soft);
            } else {
                // 明确写回卡片底色：ghost 的透明底会继承行 hover 的提亮，
                // 截图/叠图时看起来两态都是“有一块灰底”。
                lock = lock.bg(t.surface);
            }
            let mut row = LocationRow::new(
                format!("root-row-{ix}"),
                format!("root-path-{ix}"),
                format!("root-meta-{ix}"),
                full,
            )
            .protected(on)
            .meta(meta)
            // 锁形开关＝保护区唯一入口（§5.1）：开即该位置根目录进保护区，再点解除。
            .trailing(clickable(format!("loc-lock-{ix}"), lock));
            if on {
                row = row.trailing(clickable(
                    format!("loc-badge-{ix}"),
                    StatusTag::new(tr("保护中"))
                        .tone(TagTone::Primary)
                        .bg(Some(t.primary_soft))
                        .font(11.)
                        .pad(7., 0.)
                        .radius(3.)
                        .height(20.),
                ));
            }
            row = row
                .trailing(
                    StatusTag::new(tr(indexed))
                        .font(11.)
                        .pad(7., 0.)
                        .radius(3.)
                        .height(20.),
                )
                .trailing(
                    Button::new(("rm-root", ix))
                        .ghost()
                        .label("×")
                        .on_click(cx.listener(move |this, _, _, cx| this.remove_root(ix, cx))),
                );
            locs = locs.child(row);
        }
        roots_card = roots_card.child(
            // 原型 `.loc-list{margin-top:12}`：拖放区与位置列表之间是 12，不是卡身的 16。
            v_flex()
                .w_full()
                .gap_3()
                .child(clickable(
                    "pick-folder",
                    DropZone::new(
                        "dropzone",
                        tr("拖入文件夹，或点击选择"),
                        tr("可同时加入多个磁盘与移动硬盘；加入后自动识别介质类型"),
                    )
                    .on_click(cx.listener(|this, _, window, cx| this.pick_folder(window, cx))),
                ))
                .child(locs),
        );
        roots_card.into_any_element()
    }
}
