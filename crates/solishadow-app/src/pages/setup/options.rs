//! 比对选项与进阶开关：最小文件、确认级别、三条基础开关与 v1.1 的两条。

use gpui_kit::component::switch::Switch;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::i18n::t as tr;
use crate::state::*;
use solishadow_core::Confirm;
impl AppState {
    pub(super) fn setup_options(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let mut opts = Card::with_id("head-opts", "比对选项");
        // 原型 opt-grid：两列，字段标签在上、分段控件在下，行距 12 / 列距 16。
        const MIN_SIZES: [u64; 5] = [0, 8 * 1024, 64 * 1024, 1024 * 1024, 10 * 1024 * 1024];
        let min_selected = MIN_SIZES
            .iter()
            .position(|&n| self.min_size == n)
            .unwrap_or(0);
        let min_items: Vec<(ElementId, SharedString)> = MIN_SIZES
            .iter()
            .enumerate()
            .map(|(ix, &n)| {
                // 0 用"0 KB"而不是 human(0) 的 "0 B"：这一档的意思是"不过滤"。
                let label = if n == 0 {
                    "0 KB".to_string()
                } else {
                    human(n)
                };
                (
                    SharedString::from(format!("seg-min-{ix}")).into(),
                    label.into(),
                )
            })
            .collect();
        let min_entity = cx.entity();
        // 外包一层稳定 id：分段轨道（30 px，含 2 px 内距）要能被验收脚本读到，
        // 而 `ToggleGroup` 只给每一项注册 test_support、不给轨道本身注册。
        let min_track = clickable(
            "seg-min",
            Segmented::new("seg-min", min_items, min_selected)
                .fill()
                .height(26.)
                .on_select(move |ix, _, cx| {
                    let n = MIN_SIZES[ix];
                    min_entity.update(cx, |this, cx| this.set_min_size(n, cx));
                }),
        );

        let confs = [Confirm::Sample, Confirm::Full, Confirm::Byte];
        let conf_selected = confs.iter().position(|c| *c == self.confirm).unwrap_or(0);
        let conf_items: Vec<(ElementId, SharedString)> = confs
            .iter()
            .enumerate()
            .map(|(ix, c)| {
                (
                    SharedString::from(format!("seg-conf-{ix}")).into(),
                    tr(c.label()),
                )
            })
            .collect();
        let conf_entity = cx.entity();
        let conf_track = Segmented::new("seg-conf", conf_items, conf_selected)
            .fill()
            .height(26.)
            .on_select(move |ix, _, cx| {
                conf_entity.update(cx, |this, cx| this.set_confirm(confs[ix], cx));
            })
            .into_any_element();
        let min_field = opt_field(cx, "opt-field-min", "最小文件", false, min_track);
        let conf_field = opt_field(cx, "opt-field-conf", "确认级别", true, conf_track);

        // 采样窗口：前缀阶段每个候选读多少。档位来自内核，桌面与 CLI 共用同一份名单。
        let windows = solishadow_core::PREFIX_WINDOWS;
        let win_selected = windows
            .iter()
            .position(|&n| n == self.prefix_len)
            .unwrap_or(0);
        let win_items: Vec<(ElementId, SharedString)> = windows
            .iter()
            .enumerate()
            .map(|(ix, &n)| {
                (
                    SharedString::from(format!("seg-window-{ix}")).into(),
                    human(n as u64).into(),
                )
            })
            .collect();
        let win_entity = cx.entity();
        let win_track = clickable(
            "seg-window",
            Segmented::new("seg-window", win_items, win_selected)
                .fill()
                .height(26.)
                .on_select(move |ix, _, cx| {
                    let n = windows[ix];
                    win_entity.update(cx, |this, cx| this.set_prefix_len(n, cx));
                }),
        );
        let win_field = opt_field(cx, "opt-field-window", "采样窗口", true, win_track);
        let grid = div()
            .id("opt-grid")
            .test_support()
            .w_full()
            .grid()
            .grid_cols(2)
            .gap_x(px(16.))
            .gap_y(px(12.))
            .child(min_field)
            .child(conf_field)
            .child(win_field);
        // 说明紧跟在选项下方（原型 `.opt-grid` 后 margin-top 8），不堆到卡片底部。
        let opts_top = v_flex()
            .w_full()
            .gap_2()
            .child(grid)
            .child(
                div()
                    .id("opt-note")
                    .test_support()
                    .text_size(px(11.))
                    .line_height(relative(1.55))
                    .text_color(t.muted_foreground)
                    .child(tr("采样窗口只决定前缀读多少：8 KB 读盘最少，同尺寸大文件更容易在前缀上撞车；这些假候选会被全量确认逐份读掉。窗口越大判别力越强，但也读得越多。")),
            );
        // 三个开关行：标题 13 / 副标题 12，行内上下各 8 px（原型 switch-row）。
        // 说明与开关块之间是 12 px（原型 `margin-top:12`），不是卡身的 16。
        let switch_block = v_flex()
            .w_full()
            .gap_0()
            .mt_3()
            .child(
                FieldRow::switch("opt-row-0", tr("只比对图片"))
                    .sub(tr("跳过视频、文档与压缩包，扫描更快"))
                    .control(clickable(
                        "opt-images-only",
                        Switch::new("opt-images-only-switch")
                            .checked(self.images_only)
                            .on_click(cx.listener(|this, on: &bool, _, cx| {
                                this.set_images_only(*on, cx);
                            })),
                    )),
            )
            .child(
                FieldRow::switch("opt-row-1", tr("使用已索引的文件列表"))
                    .sub(tr("直接读 NTFS 文件表，跳过目录遍历；非 NTFS 盘自动回退"))
                    .control(clickable(
                        "opt-use-index",
                        Switch::new("opt-use-index-switch")
                            .checked(self.use_index)
                            .on_click(cx.listener(|this, on: &bool, _, cx| {
                                this.set_use_index(*on, cx);
                            })),
                    )),
            )
            .child(
                FieldRow::switch("opt-row-2", tr("慢盘自动降级并提示"))
                    .sub(tr("预计超过 30 分钟时改用采样确认，结果里标明置信级别"))
                    .control(clickable(
                        "opt-slow-auto",
                        Switch::new("opt-slow-auto-switch")
                            .checked(self.slow_auto)
                            .on_click(cx.listener(|this, on: &bool, _, cx| {
                                this.set_slow_auto(*on, cx);
                            })),
                    )),
            );

        opts = opts.child(
            v_flex()
                .w_full()
                .gap_0()
                .child(opts_top)
                .child(switch_block),
        );
        opts.into_any_element()
    }
}

impl AppState {
    pub(super) fn setup_more(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let plans = self.media_plans();
        // v1.1 的两个开关（MFT 直读 / 相似图）单独成卡：
        // 原型「比对选项」只到三条开关为止，多出来的属于进阶项。
        let mut more = Card::with_id("head-more", "更多选项");
        more = more
            .child(
                FieldRow::switch("opt-row-3", tr("NTFS 直读枚举"))
                    .sub(tr("直接读 MFT，百万文件更快；需要管理员权限，拿不到卷句柄会自动回退目录遍历。整盘扫描收益最大，只扫小目录时会先枚举整卷，可能比遍历更慢"))
                    .control(clickable(
                        "opt-mft",
                        Switch::new("opt-mft-switch")
                            .checked(self.use_mft)
                            .on_click(cx.listener(|this, on: &bool, _, cx| {
                                this.set_use_mft(*on, cx);
                            })),
                    )),
            )
            .child(
                FieldRow::switch("opt-row-4", tr("同时找相似图片"))
                    .sub(tr("精确重复之后按 dHash 找视觉相近的图；只在结果页作参考，不进删除队列"))
                    .control(clickable(
                        "opt-similar",
                        Switch::new("opt-similar-switch")
                            .checked(self.similar)
                            .on_click(cx.listener(|this, on: &bool, _, cx| {
                                this.set_similar(*on, cx);
                            })),
                    )),
            );
        // 慢盘建议：并发会自动降下来，但"全量读 21 GB"这条时间账只有用户能决定值不值。
        if plans.iter().any(|p| p.media.is_slow()) && self.confirm != Confirm::Sample {
            more = more.child(
                div()
                    .text_xs()
                    .line_height(relative(1.45))
                    .text_color(t.warn)
                    .child(tr("检测到慢盘（HDD / USB / 网络盘）：建议先用采样确认跑一轮；采样窗口默认 8 KiB，读盘已经最省。")),
            );
        }
        // 上轮如果开了直读却仍然走了遍历，把原因写在开关下面，避免"开关没生效"的疑惑。
        more = more.when(
            self.ever_scanned
                && self.use_mft
                && self.stats.enum_method == solishadow_core::EnumMethod::Walk,
            |el| {
                el.child(
                    div()
                        .text_xs()
                        .line_height(relative(1.45))
                        .text_color(t.muted_foreground)
                        .child(tr("上轮走了目录遍历：没拿到卷句柄（直读需要管理员权限）或不在 NTFS 上。")),
                )
            },
        );
        more.into_any_element()
    }
}

fn opt_field(
    cx: &mut Context<AppState>,
    id: &'static str,
    label: &'static str,
    span: bool,
    control: impl IntoElement,
) -> AnyElement {
    let t = tokens(cx);
    v_flex()
        .id(id)
        .test_support()
        .min_w_0()
        .gap_1p5()
        .when(span, |s| s.col_span_full())
        .child(
            div()
                .text_xs()
                .line_height(relative(1.45))
                .text_color(t.muted_foreground)
                .child(tr(label)),
        )
        .child(control)
        .into_any_element()
}
