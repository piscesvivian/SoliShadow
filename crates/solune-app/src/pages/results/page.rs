//! 重复结果页的骨架：空态语境、三栏宽度与页脚执行条。

use gpui_kit::base::v_virtual_list;
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::i18n::t as tr;
use crate::state::*;

/// 组内卡片区一次最多画多少个：卡片图同时只允许存在约 300 张（§8.10）。
pub(super) const MAX_TILES: usize = 12;

/// 三栏宽度照原型 `.rgrid`：308 / 自适应 / 372。
pub(super) const GROUPS_W: f32 = 308.;
pub(super) const PREVIEW_W: f32 = 372.;

impl AppState {
    pub(crate) fn render_results(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = tokens(cx);
        let stale = self.is_stale();

        // 相似图片走独立视图：它没有"每组留一份"的判定语义，不能混进重复结果。
        if self.results.tab == ResultTab::Similar {
            return self.render_similar(window, cx);
        }

        // 空态分两种语境：扫描中空 ≠ 扫描完空，同一句"暂无数据"含义相反。
        if self.groups.is_empty() {
            let (title, hint) = if self.scanning {
                (
                    "这一类还没有结果",
                    "扫描仍在进行，组会陆续出现；中止后可查看「为什么是空的」",
                )
            } else if self.ever_scanned {
                // 一组都没有时，空态也要跟着当前页签走。否则点「重复图片 / 重复文件」
                // 文案一模一样，看起来像页签没生效（6000 个不同大小的文件正是这种场景）。
                match self.results.tab {
                    ResultTab::Files => (
                        "没有找到重复文件",
                        "可以换个位置、放宽最小文件，或用「重新扫描」再跑一遍",
                    ),
                    _ => (
                        "没有找到重复图片",
                        "可以换个位置、放宽最小文件，或检查是否开启了「只比对图片」",
                    ),
                }
            } else {
                (
                    "还没有结果",
                    "去「扫描设置」选好位置后开扫；扫描过程中也能切回来看",
                )
            };
            let mut rows: Vec<AnyElement> = vec![self.render_toolbar(window, cx)];
            if self.scanning {
                rows.push(self.render_scan_dock(cx));
            }
            rows.push(self.render_rule_bar(window, cx));
            // 扫描结束时读取失败可能真实存在，却在结果页只剩一句空态。
            // 把失败数带到这里，并指向扫描进度里的「异常」筛选，用户才知道去哪儿核。
            let hint = if self.stats.read_errors > 0 {
                format!(
                    "{} · {} {} · {}",
                    tr(hint),
                    self.stats.read_errors,
                    tr("个文件读取失败"),
                    tr("详见扫描进度的「异常」筛选")
                )
            } else {
                tr(hint).to_string()
            };
            let body = EmptyState::new(tr(title), hint).hint_width(460.);
            return PageShell::body(div(), "results-empty-body", body)
                .rows(rows)
                .footer(self.render_action_bar(window, cx))
                .into_any_element();
        }

        // 组列表是虚拟列表：10 万组也只渲染视口内的行。
        let vis = std::rc::Rc::new(self.visible_indices());
        // 有结果但当前页签/关键词下一条都不剩：给"没有匹配的组"，而不是空三栏。
        if vis.is_empty() {
            let mut rows: Vec<AnyElement> = vec![self.render_toolbar(window, cx)];
            if self.scanning {
                rows.push(self.render_scan_dock(cx));
            }
            rows.push(self.render_rule_bar(window, cx));
            let body = EmptyState::new(tr("没有匹配的组"), tr("换个关键词，或切换上方分类"));
            return PageShell::body(div(), "results-empty-body", body)
                .rows(rows)
                .footer(self.render_action_bar(window, cx))
                .into_any_element();
        }
        self.ensure_row_sizes(vis.len());
        let sizes = self.results.rows_size.clone();
        let vis_for_rows = vis.clone();
        let list = v_virtual_list(
            cx.entity(),
            "groups",
            sizes,
            move |this: &mut AppState, range, _w, cx| {
                range
                    .map(|pos| {
                        let group_ix = vis_for_rows.get(pos).copied().unwrap_or(pos);
                        this.render_group_row(group_ix, pos, cx).into_any_element()
                    })
                    .collect::<Vec<_>>()
            },
        )
        // 滚动句柄挂在页面状态上：虚拟列表自身每帧新建句柄，不接回旧句柄的话
        // 滚轮位移在下一帧就归零，表现为“组列表滚不动”。
        .track_scroll(&self.results.groups_scroll)
        .flex_1()
        .min_h_0();

        // 组列表 + 组内卡片仍然可拖拽分栏；预览列单独挂在右侧，
        // 用固定宽度而不是第三块面板：三块面板时固定宽会被内容的最小宽度顶开，
        // 在 1440 宽窗口里预览能被挤到屏幕外（实测 551 px）。
        // 栏宽照原型 .rgrid：308 / 自适应 / 372。
        let cols = h_resizable("results-cols")
            .child(
                resizable_panel()
                    .size(px(GROUPS_W))
                    .size_range(px(240.)..px(560.))
                    .fixed()
                    .child(
                        v_flex()
                            .id("groups-pane")
                            .test_support()
                            .size_full()
                            .min_h_0()
                            .min_w_0()
                            .bg(t.surface)
                            .border_r_1()
                            .border_color(t.border)
                            .child(self.render_groups_head(cx))
                            // 左栏列表区照原型 `.groups-list` 的 8 px 内边距。
                            .child(div().flex_1().min_h_0().min_w_0().p_2().child(list))
                            .child(self.render_groups_foot(cx)),
                    ),
            )
            .child(
                resizable_panel()
                    .size_range(px(320.)..px(1600.))
                    .fixed()
                    .child(
                        div()
                            .size_full()
                            .min_w_0()
                            .overflow_hidden()
                            // 中栏铺页面底色（原型 `.files` 用 --bg = #f6f7f9），
                            // 与左/右两列的白底形成三栏分界。
                            .bg(t.background)
                            .child(self.render_group_detail(cx)),
                    ),
            );

        let show_preview = self.frame.0 >= 1240.;
        let mut body = h_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .min_w_0()
            .overflow_hidden()
            .items_stretch()
            .child(div().flex_1().min_w_0().child(cols));
        if show_preview {
            body = body.child(
                div()
                    .w(px(PREVIEW_W))
                    .flex_shrink_0()
                    .min_w_0()
                    .h_full()
                    .overflow_hidden()
                    .child(
                        div()
                            .id("preview-pane")
                            .test_support()
                            .size_full()
                            .min_w_0()
                            .overflow_hidden()
                            .child(self.render_preview(cx)),
                    ),
            );
        }

        let mut rows: Vec<AnyElement> = Vec::new();
        if stale {
            rows.push(self.render_stale_bar(cx));
        }
        rows.push(self.render_toolbar(window, cx));
        if self.scanning {
            rows.push(self.render_scan_dock(cx));
        }
        rows.push(self.render_rule_bar(window, cx));
        if let Some(info) = self.abort.clone() {
            rows.push(self.render_abort_bar(info, cx));
        }
        // 结果页不设页头（原型 #view-results 直接从工具条起）：它是一张工作台，
        // 标题会白占 104 px，把三栏整体往下推。
        PageShell::body(div(), "results-body", body)
            .rows(rows)
            .footer(self.render_action_bar(window, cx))
            .page_bg()
            .into_any_element()
    }
}
