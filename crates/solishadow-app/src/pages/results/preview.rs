//! 右列：选中文件的预览（图片 / 文本 / 元数据）与底部操作。

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::i18n::t as tr;
use crate::i18n::tf;
use crate::state::*;

use crate::app::design::{control, fs};
use super::page::PREVIEW_W;
use super::util::{full_path, hash_prefix, unix_time};

impl AppState {
    // ── 预览 ───────────────────────────────────────────────────────────

    pub(super) fn render_preview(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        // 原型 `--mono`：哈希与路径用等宽字，宽度估算也按等宽算。
        let mono = cx.theme().mono_font_family.clone();
        let focus = self
            .selected_group()
            .and_then(|g| {
                g.files
                    .get(self.focus_file.min(g.files.len().saturating_sub(1)))
            })
            .cloned();
        let group = self.selected_group().cloned();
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
            .bg(t.surface)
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
                            .ghost()
                            .xsmall()
                            .h(px(26.))
                            .label(tr("对比"))
                            .disabled(!some)
                            .on_click(cx.listener(|this, _, _, cx| this.open_compare(cx))),
                    )
                    .child(
                        Button::new("preview-reveal")
                            .ghost()
                            .xsmall()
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
                    ),
            );

        // 原型 `.pv-stage`：checkered 底、12 px 内边距；图最高 260 px。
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
        // 用户口径：预览图满宽、8 px 圆角 —— 槽铺满舞台宽度（372 - 24 内边距）。
        let slot = |inner: AnyElement| {
            h_flex()
                .w_full()
                .h(px(control::PREVIEW_IMG_H))
                .items_center()
                .justify_center()
                .overflow_hidden()
                .rounded(px(control::PREVIEW_RADIUS))
                .child(inner)
        };
        match &focus {
            Some(f) if f.is_image() => {
                self.ensure_thumb(&f.path, f.size, f.mtime, cx);
                // 预览面板只按 260 px 高显示；直接给原图会让 GPUI 在后台
                // 把整张 5 MB 的 JPEG 读进来，移动硬盘上要好几秒，看起来就是"先卡死"。
                // 缩略图失败时 `thumbs::ensure` 会退回原图路径；原图也不存在时
                // 直接交给 img() 只会得到一块空白，这里显式区分“生成中”和“打不开”。
                let (src, failed) = match self.thumbs.get(&f.path).cloned() {
                    Some(p) if p.exists() => (Some(p), false),
                    Some(_) => (None, true),
                    None => (None, false),
                };
                let ctx_path = f.path.clone();
                stage = stage.on_mouse_up(
                    MouseButton::Right,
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
                    slot(
                        img(src)
                            .w_full()
                            .h_full()
                            .rounded(px(control::PREVIEW_RADIUS))
                            .object_fit(ObjectFit::Cover)
                            .into_any_element(),
                    )
                } else {
                    slot(
                        div()
                            .text_size(px(fs::XS))
                            .text_color(t.muted_foreground)
                            .child(if failed {
                                tr("无法预览这张图")
                            } else {
                                tr("正在生成缩略图…")
                            })
                            .into_any_element(),
                    )
                };
                stage = stage.child(inner);
            }
            _ => {
                stage = stage.child(slot(
                    div()
                        .text_xs()
                        .text_color(t.muted_foreground)
                        .child(tr("没有可预览的图片"))
                        .into_any_element(),
                ));
            }
        }
        pane = pane.child(stage);

        // 正文：原型 `.pv-body`（12 px 内边距、12 px 间距）单独滚动，头与舞台不滚。
        // 800 高窗口里标题栏吃掉 36 px，舞台又是定高 284，纵向留白比原型紧一档：
        // 左右仍 12，上下收到 8；否则最后一行哈希会滑出可视区。
        let mut info_pane = v_flex()
            .id("preview-body")
            .test_support()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .px_3()
            .py_2()
            .gap_2();
        // 底注在正文滚动区之外（原型 `.pv-note` 钉在列底），所以先留一个槽位。
        let mut note: Option<String> = None;
        // 操作按钮同样钉在正文下方：窗口只有 800 高时（标题栏吃掉 36 px）滚动区
        // 放不下「名称 + 6 行元信息 + 按钮」，按钮会滑出可视区。
        let mut actions: Option<AnyElement> = None;

        if let Some(f) = focus {
            let protected = self.is_protected(&f.path);
            let kept = self.is_kept(&f.path);
            // 「凭什么是这一份留下 / 凭什么删我」：以前预览只有「保留 / 移入回收站」，
            // 用户看不到是谁做的决定。这里把**原因**单列一行，标签随判定换：
            // 保留的读「保留原因」，待删的读「删除原因」——两句话各自成立，
            // 不用让用户先想"依据"是谁的依据。规则用顶部规则栏的圈号（①②③…）点名，
            // 好让"规则②"和规则栏里的「② 文件名更短」对得上。
            let (reason_label, reason): (&'static str, SharedString) =
                if matches!(self.overrides.get(&f.path), Some(true)) {
                    ("保留原因", tr("手动保留"))
                } else if protected {
                    ("保留原因", tr("保护文件夹 · 永不删除"))
                } else if matches!(self.overrides.get(&f.path), Some(false)) {
                    ("删除原因", tr("手动移入回收站"))
                } else if let Some(g) = group.as_ref() {
                    let best = best_index(&g.files, &self.rules, &self.protected, &self.dims);
                    let rule = deciding_rule(&g.files, best, &self.rules, &self.protected, &self.dims);
                    match (kept, rule) {
                        (true, Some(r)) => (
                            "保留原因",
                            tf("规则{} {}", &[&r.mark(), &tr(r.label())]).into(),
                        ),
                        // 全组在现行规则下打平（同长度、都无副本标记…）：没有规则赢，
                        // 留下的是先扫到的那份，得直说，别让人以为规则算错了。
                        (true, None) => ("保留原因", tr("全部规则打平，留下先扫到的那份")),
                        (false, Some(r)) => (
                            "删除原因",
                            tf("同组有更优的一份：规则{} {}", &[&r.mark(), &tr(r.label())]).into(),
                        ),
                        (false, None) => ("删除原因", tr("同组打平，留下的是先扫到的那份")),
                    }
                } else if kept {
                    ("保留原因", tr("手动保留"))
                } else {
                    ("删除原因", tr("手动移入回收站"))
                };
            let dir = f.path.parent().map(|p| p.to_path_buf());
            let full_hash = group.as_ref().map(|g| g.hash_hex()).unwrap_or_default();
            let provisional = group.as_ref().map(|g| g.provisional).unwrap_or(false);
            let hash_len = group.as_ref().map(|g| g.files.len()).unwrap_or(0);
            // 底注里的窗口要跟这一轮真实读的窗口一致（默认 8 KB，可调）。
            let window_kb = if self.stats.prefix_len > 0 {
                self.stats.prefix_len / 1024
            } else {
                self.prefix_len as u64 / 1024
            };
            let mtime = f
                .mtime
                .map(|t| {
                    t.duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or(0)
                })
                .unwrap_or(0);
            // 尺寸在文件头里，规则④用它比较；预览顺手展示，用户能自己复核"留高分辨率那份"。
            // 之前只在「像素更高」规则打开时才批量读 dims，预览永远拿不到 → 一律 "—"。
            // 这里对当前预览图单独补一次文件头读取，并把"读取中 / 读失败"分开显示。
            if f.is_image() && !self.dims.contains_key(&f.path) {
                self.ensure_dims_for(&f.path, cx);
            }
            let resolution = if !f.is_image() {
                "—".to_string()
            } else {
                match self.dims.get(&f.path).copied() {
                    Some(Some((w, h))) => format!("{w} × {h} px"),
                    Some(None) => tr("读取失败").to_string(),
                    None => tr("读取中…").to_string(),
                }
            };
            let drive = f
                .path
                .components()
                .next()
                .map(|c| c.as_os_str().to_string_lossy().to_string())
                .unwrap_or_default();
            let disk = self
                .devices
                .iter()
                .find(|d| f.path.starts_with(&d.root))
                .map(|d| format!("{drive} · {}", d.media.label()))
                .unwrap_or(drive);
            let decision = if kept {
                div()
                    .text_color(t.success)
                    .child(tr("保留"))
                    .into_any_element()
            } else {
                div()
                    .text_color(t.danger)
                    .child(tr("移入回收站"))
                    .into_any_element()
            };

            // 原型 `.pv-body`：标题 13 半粗、路径 11 更淡；`.pv-rows` 每行 19 高，
            // 标签 11 淡色在左、值 12 贴右缘（space-between，没有固定标签列）。
            let row = |label: &'static str, value: AnyElement| {
                h_flex()
                    .w_full()
                    .h(px(control::KV_ROW_H))
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(control::KV_LABEL_FS))
                            .line_height(px(control::KV_ROW_H))
                            .text_color(t.faint)
                            .child(tr(label)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_right()
                            .text_size(px(control::KV_VALUE_FS))
                            .line_height(px(control::KV_ROW_H))
                            .child(value),
                    )
                    .into_any_element()
            };
            let text_value = |s: String| div().child(s).into_any_element();
            let hash = group.as_ref().map(|g| g.hash).unwrap_or([0; 32]);
            // 哈希按可用宽度自适应：预览列固定 372，减掉正文左右各 12 的内边距、
            // 「BLAKE3」标签（11 px ≈ 54）与 16 的间距，再按等宽 11 px 的 6.9 px/字符
            // 估算（留 1 px 余量，避免最后一位顶到内边距上）。
            let hash_chars = (((PREVIEW_W - 24. - 54. - 16.) / 6.9).floor() as usize).max(12);
            let hash_text = hash_prefix(&hash, hash_chars);
            let rows = v_flex()
                .id("pv-rows")
                .test_support()
                .w_full()
                .gap(px(4.))
                .border_t_1()
                .border_color(t.border)
                .pt_2()
                .child(row("判定", decision))
                .child(row(reason_label, text_value(reason.to_string())))
                .child(row("大小", text_value(human(f.size))))
                .child(row("分辨率", text_value(resolution)))
                .child(row("修改时间", text_value(unix_time(mtime))))
                .child(row("所在磁盘", text_value(disk)))
                .child(row(
                    if provisional { "前缀哈希" } else { "BLAKE3" },
                    div()
                        .id("pv-hash")
                        .min_w_0()
                        .truncate()
                        .font_family(mono.clone())
                        .text_size(px(fs::XS))
                        // 省略号是显示需要，不是数据；悬停给完整 64 位与「全组共用」的口径。
                        .tooltip({
                            let tip = SharedString::from(format!(
                                "{}\n全组 {} 份共用此哈希",
                                full_hash, hash_len
                            ));
                            move |window, cx| Tooltip::new(tip.clone()).build(window, cx)
                        })
                        .child(hash_text)
                        .into_any_element(),
                ));

            // 原型 `.pv-name` / `.pv-path` 是 `word-break:break-all`：名字与路径都能折行，
            // 不省略、不截断。路径给的是原始完整路径（`dir` + 文件名）。
            let name_tip = SharedString::from(full_path(&f));
            info_pane = info_pane
                .child(
                    v_flex()
                        .w_full()
                        .min_w_0()
                        .gap_1()
                        .child(
                            div()
                                .id("pv-name")
                                .min_w_0()
                                .w_full()
                                .whitespace_normal()
                                .text_size(px(fs::MD))
                                .line_height(px(19.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .tooltip({
                                    let tip = name_tip.clone();
                                    move |window, cx| {
                                        Tooltip::new(tip.clone()).build(window, cx)
                                    }
                                })
                                .child(f.name.clone()),
                        )
                        .child(
                            div()
                                .id("pv-path")
                                .min_w_0()
                                .w_full()
                                .whitespace_normal()
                                .font_family(mono.clone())
                                .text_size(px(fs::XS))
                                .line_height(px(16.5))
                                .text_color(t.muted_foreground)
                                .tooltip(move |window, cx| {
                                    Tooltip::new(name_tip.clone()).build(window, cx)
                                })
                                .child(full_path(&f)),
                        ),
                )
                .child(rows);
            actions = Some(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(clickable(
                        "preview-protect",
                        Button::new("protect-dir")
                            .xsmall()
                            .h(px(26.))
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
                    ))
                    .child(
                        Button::new("copy-hash")
                            .ghost()
                            .xsmall()
                            .h(px(26.))
                            .label(tr("复制哈希"))
                            .tooltip(tf("{}\n全组 {} 份共用此哈希", &[&full_hash, &hash_len]))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(full_hash.clone()));
                                this.last_action = Some("已复制完整哈希".to_string());
                                cx.notify();
                            })),
                    )
                    .into_any_element(),
            );
            note = Some(if provisional {
                tf(
                    "校验方式：仅前缀 {} KB（采样档）。同组只代表前缀一致，删除前建议切到全量确认重扫。",
                    &[&window_kb],
                )
            } else {
                tf(
                    "校验方式：大小 → 前缀 {} KB → 全量 BLAKE3。同组文件内容完全一致，可安全删除任意副本。",
                    &[&window_kb],
                )
            });
        }

        // 原型 `.pv-note`：钉在列底（margin-top auto）、上边框、11 号淡色、行高 1.6。
        pane = pane.child(info_pane);
        if let Some(actions) = actions {
            pane = pane.child(div().flex_shrink_0().w_full().px_4().pb_2().child(actions));
        }
        if let Some(note) = note {
            pane = pane.child(
                div()
                    .flex_shrink_0()
                    .w_full()
                    .px_4()
                    .py_2()
                    .border_t_1()
                    .border_color(t.border)
                    .text_size(px(fs::XS))
                    .line_height(px(17.6))
                    .text_color(t.faint)
                    .child(note),
            );
        }
        pane.into_any_element()
    }
}
