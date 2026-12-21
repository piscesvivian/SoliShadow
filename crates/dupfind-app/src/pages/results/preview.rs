//! 右列：选中文件的预览（图片 / 文本 / 元数据）与底部操作。

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::i18n::t as tr;
use crate::state::*;

use super::util::{short_hash, unix_time};

impl AppState {
    // ── 预览 ───────────────────────────────────────────────────────────

    pub(super) fn render_preview(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let focus = self
            .selected_group()
            .and_then(|g| g.files.get(self.focus_file.min(g.files.len().saturating_sub(1))))
            .cloned();
        let group = self.selected_group().cloned();
        let pos = self.selected;
        let file_ix = self.focus_file;
        let some = focus.is_some();

        // 原型 `.preview`：整列不设内边距，头/舞台/正文各自带内边距，中间用 1 px 分隔线。
        let mut pane = v_flex()
            .id("preview-scroll")
            .h_full()
            .w_full()
            .flex_shrink_0()
            .overflow_hidden()
            .border_l_1()
            .border_color(t.border)
            .child(
                h_flex()
                    .id("preview-head")
                    .test_support()
                    .w_full()
                    .flex_shrink_0()
                    .px_3()
                    .py_2()
                    .gap_2()
                    .items_center()
                    .border_b_1()
                    .border_color(t.border)
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(12.))
                            .line_height(px(17.4))
                            .text_color(t.muted_foreground)
                            .child(tr("预览")),
                    )
                    .child(
                        Button::new("preview-compare")
                            .small()
                            .ghost()
                            .h(px(26.))
                            .label(tr("对比"))
                            .disabled(!some)
                            .on_click(cx.listener(|this, _, _, cx| this.open_compare(cx))),
                    )
                    .child(
                        Button::new("preview-reveal")
                            .small()
                            .ghost()
                            .h(px(26.))
                            .label(tr("在资源管理器中显示"))
                            .disabled(!some)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let path = this
                                    .selected_group()
                                    .and_then(|g| g.files.get(this.focus_file))
                                    .map(|f| f.path.clone());
                                if let Some(p) = path {
                                    this.reveal(&p, cx);
                                }
                            })),
                    )
                    // 右键之外再给一个可点的入口：触摸板/键盘用户也能用同一组命令。
                    .child(clickable(
                        "preview-more",
                        Button::new("preview-more-btn")
                            .small()
                            .ghost()
                            .h(px(26.))
                            .label("…")
                            .disabled(!some)
                            .on_click(cx.listener(|this, _, _, cx| {
                                let path = this
                                    .selected_group()
                                    .and_then(|g| g.files.get(this.focus_file))
                                    .map(|f| f.path.clone());
                                if let Some(p) = path {
                                    let (x, y) = (this.frame.0 - 380., 256.);
                                    this.open_ctx_menu(p, x, y, cx);
                                }
                            })),
                    )),
            );

        // 原型 `.pv-stage`：12 px 内边距 + 最高 260 px 的图，舞台因此固定 284 px。
        let mut stage = h_flex()
            .id("preview-image")
            .test_support()
            .w_full()
            .flex_shrink_0()
            .p_3()
            .bg(t.muted)
            .items_center()
            .justify_center();
        // 图片槽固定 260 px 高：原型 `.pv-stage img` 的 max-height，占位态也要占住这块，
        // 否则"图还没生成"时舞台会塌成一行字，整列跟着跳。
        let slot = |inner: AnyElement| {
            h_flex()
                .w_full()
                .h(px(260.))
                .items_center()
                .justify_center()
                .overflow_hidden()
                .child(inner)
        };
        match &focus {
            Some(f) if f.is_image() => {
                self.ensure_thumb(&f.path, f.size, f.mtime, cx);
                // 预览面板只按 260 px 高显示；直接给原图会让 GPUI 在后台
                // 把整张 5 MB 的 JPEG 读进来，移动硬盘上要好几秒，看起来就是"先卡死"。
                let src = self.thumbs.get(&f.path).cloned();
                let ctx_path = f.path.clone();
                stage = stage
                    .on_mouse_up(MouseButton::Right,
                        cx.listener(move |this, e: &MouseUpEvent, _, cx| {
                            this.open_ctx_menu(
                                ctx_path.clone(),
                                f32::from(e.position.x),
                                f32::from(e.position.y),
                                cx,
                            );
                        }),
                    );
                let inner = if let Some(src) = src {
                    slot(img(src).h(px(260.)).object_fit(ObjectFit::Contain).into_any_element())
                } else {
                    slot(div()
                        .text_xs()
                        .text_color(t.muted_foreground)
                        .child(tr("正在生成缩略图…"))
                        .into_any_element())
                };
                stage = stage.child(inner);
            }
            _ => {
                stage = stage.child(slot(div()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child(tr("没有可预览的图片"))
                    .into_any_element()));
            }
        }
        pane = pane.child(stage);

        // 正文：原型 `.pv-body`（12 px 内边距、12 px 间距）单独滚动，头与舞台不滚。
        let mut info_pane = v_flex()
            .id("preview-body")
            .test_support()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .p_3()
            .gap_3();

        if let Some(f) = focus {
            let protected = self.is_protected(&f.path);
            let dir = f.path.parent().map(|p| p.to_path_buf());
            let full_hash = group
                .as_ref()
                .map(|g| g.hash_hex())
                .unwrap_or_default();
            let provisional = group.as_ref().map(|g| g.provisional).unwrap_or(false);
            let hash_len = group.as_ref().map(|g| g.files.len()).unwrap_or(0);
            let mtime = f
                .mtime
                .map(|t| {
                    t.duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or(0)
                })
                .unwrap_or(0);
            let mut info = v_flex()
                .gap_1()
                .child(div().min_w_0().text_size(px(13.)).child(f.name.clone()))
                .child(
                    div()
                        .min_w_0()
                        .text_xs()
                        .truncate()
                        .text_color(t.muted_foreground)
                        .child(f.dir.clone()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(t.muted_foreground)
                        .child(format!(
                            "{} · 修改时间 {}",
                            human(f.size),
                            unix_time(mtime)
                        )),
                );
            // 尺寸在文件头里，规则④用它比较；预览顺手展示，用户能自己复核"留高分辨率那份"。
            if let Some((w, h)) = self.dims.get(&f.path).copied().flatten() {
                info = info.child(
                    div()
                        .text_xs()
                        .text_color(t.muted_foreground)
                        .child(format!(
                            "{w}×{h} · {:.1} MP",
                            (w as f64 * h as f64) / 1_000_000.
                        )),
                );
            }
            info_pane = info_pane.child(info)
                // 哈希必须可见可复制：这是用户复核"凭什么说它们一样"的唯一手段。
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .id("hash-row")
                        .test_support()
                        .child(
                            div()
                                .text_xs()
                                .text_color(t.muted_foreground)
                                .child(if provisional {
                                    tr("前缀哈希 64 KB（采样）")
                                } else {
                                    tr("BLAKE3")
                                }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_xs()
                                .child(format!("{}…", short_hash(&group.as_ref().map(|g| g.hash).unwrap_or([0; 32])))),
                        )
                        .child(
                            Button::new("copy-hash")
                                .small()
                                .ghost()
                                .label(tr("复制"))
                                .tooltip(format!(
                                    "{}\n全组 {hash_len} 份共用此哈希",
                                    full_hash
                                ))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        full_hash.clone(),
                                    ));
                                    this.last_action = Some("已复制完整哈希".to_string());
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .child(clickable(
                            "preview-keep-only",
                            Button::new("keep-this")
                                .label(tr("只保留这张"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.keep_only(pos, file_ix, cx);
                                })),
                        ))
                        .child(clickable(
                            "preview-protect",
                            Button::new("protect-dir")
                                .label(if protected {
                                    tr("取消保护此文件夹")
                                } else {
                                    tr("保护此文件夹")
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(dir) = dir.clone() {
                                        this.protect_dir(dir, cx);
                                    }
                                })),
                        )),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(t.muted_foreground)
                        .child(if provisional {
                            tr("校验方式：仅前缀 64 KB（采样档）。同组只代表前缀一致，删除前建议切到全量确认重扫。")
                        } else {
                            tr("校验方式：大小 → 前缀 64 KB → 全量 BLAKE3。同组文件内容完全一致，可安全删除任意副本。")
                        }),
                );
        }

        pane.child(info_pane).into_any_element()
    }
}
