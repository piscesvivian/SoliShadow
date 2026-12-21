//! 结果页顶部：页签与排序、搜索框、扫描 dock（重扫 / 配置快照）。

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{Disableable as _, Sizable as _, Size, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::*;
use crate::i18n::t as tr;
use crate::state::*;

impl AppState {
    /// 组列表表头：排序（原型是 `按可释放空间 ▾`，这里用分段控件承接三种排序）+ 组数。
    pub(super) fn render_groups_head(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let sel = SortKey::ALL
            .iter()
            .position(|&k| k == self.results.sort)
            .unwrap_or(0);
        let this = cx.entity();
        let count = self.count_tab(self.results.tab);
        h_flex()
            .id("sort-row")
            .test_support()
            .w_full()
            .flex_shrink_0()
            .h(px(41.))
            .min_h_0()
            .overflow_hidden()
            .px_4()
            .py_2()
            .gap_2()
            .items_center()
            .border_b_1()
            .border_color(tokens(cx).border)
            .child(
                TabBar::new("sort-tabs")
                    .segmented()
                    .with_size(Size::XSmall)
                    .selected_index(sel)
                    .children(SortKey::ALL.iter().map(|k| Tab::new().label(tr(k.label()))))
                    .on_click(move |ix, _w, cx| {
                        let key = SortKey::ALL[(*ix).min(SortKey::ALL.len() - 1)];
                        this.update(cx, |s, cx| s.set_sort(key, cx));
                    }),
            )
            .child(div().flex_1())
            .child(
                div()
                    .flex_shrink_0()
                    .text_xs()
                    .text_color(tokens(cx).muted_foreground)
                    .child(format!("{count} 组")),
            )
            .into_any_element()
    }

    /// 组列表脚注：原型 `.groups-foot` 的「显示 N 组 · 继续滚动加载」。
    pub(super) fn render_groups_foot(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let count = self.count_tab(self.results.tab);
        h_flex()
            .id("groups-foot")
            .test_support()
            .w_full()
            .flex_shrink_0()
            .px_3()
            .py_2()
            .border_t_1()
            .border_color(t.border)
            .text_xs()
            // 原型 `.groups-foot` 是 11 px 字号 + 行高 1.45：行高必须写死，
            // 否则组件默认行高（≈1.7em）会把 33 px 的脚注撑到 36 px。
            .line_height(px(15.95))
            .text_color(t.muted_foreground)
            .child(format!("显示 {count} 组 · 继续滚动加载"))
            .into_any_element()
    }

    // ── 工具条 ─────────────────────────────────────────────────────────

    /// 搜索框在窗口创建时就初始化：`InputState::new` 需要 `Window`，
    /// 放到渲染里创建会踩"渲染期间建实体"的坑。
    pub(crate) fn init_search(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        if let Some(s) = &self.results.search {
            return s.clone();
        }
        let input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(tr("筛选文件名或路径").to_string())
        });
        cx.subscribe_in(&input, window, |this, input, event, _w, cx| match event {
            InputEvent::Change => {
                let value = input.read(cx).value().to_string();
                this.set_filter(value, cx);
            }
            InputEvent::Focus => {
                this.results.search_focused = true;
            }
            InputEvent::Blur => {
                this.results.search_focused = false;
            }
            _ => {}
        })
        .detach();
        self.results.search = Some(input.clone());
        input
    }

    pub(crate) fn render_toolbar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let input = self.init_search(window, cx);
        let sel = ResultTab::ALL
            .iter()
            .position(|&tab| tab == self.results.tab)
            .unwrap_or(0);
        let elapsed = self
            .elapsed()
            .map(human_duration)
            .unwrap_or_else(|| "—".to_string());
        let read = human(self.scan_read_bytes().max(
            self.stats.prefix_bytes + self.stats.full_bytes,
        ));
        let this = cx.entity();
        let tabs = TabBar::new("result-tabs")
            .segmented()
            .with_size(Size::Medium)
            .selected_index(sel)
            .children(ResultTab::ALL.iter().map(|tab| {
                let n = self.count_tab(*tab);
                Tab::new().label(format!("{} {} 组", tr(tab.label()), n))
            }))
            .on_click(move |ix, _w, cx| {
                let tab = ResultTab::ALL[(*ix).min(ResultTab::ALL.len() - 1)];
                this.update(cx, |s, cx| s.set_tab(tab, cx));
            });
        let banner = self.banner.clone();

        h_flex()
            .id("results-toolbar")
            .test_support()
            .w_full()
            .min_h_0()
            .flex_shrink_0()
            .overflow_hidden()
            .h(px(46.))
            .px_4()
            .gap_3()
            .items_center()
            .border_b_1()
            .border_color(t.border)
            .bg(t.surface)
            .child(div().id("result-tabs").test_support().child(tabs))
            .child(
                div()
                    .flex_shrink_0()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child(format!("用时 {elapsed} · 读取 {read}")),
            )
            .when_some(banner, |el, chip| {
                el.child(StatusTag::new(chip).pad(8., 2.).radius(4.))
            })
            .child(div().flex_1())
            .child(clickable(
                "filter-input",
                Input::new(&input).w(px(230.)).h(px(28.)),
            ))
            .child(clickable(
                "toolbar-undo",
                Button::new("toolbar-undo-btn")
                    .label(tr("撤销"))
                    .ghost()
                    .disabled(self.history.is_empty())
                    .tooltip(match self.history.last() {
                        Some(step) => format!("撤销：{}", step.label),
                        None => "没有可撤销的改判".to_string(),
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.undo(cx))),
            ))
            .child(clickable(
                "toolbar-redo",
                Button::new("toolbar-redo-btn")
                    .label(tr("重做"))
                    .ghost()
                    .disabled(self.redo.is_empty())
                    .tooltip(match self.redo.last() {
                        Some(step) => format!("重做：{}", step.label),
                        None => "没有可重做的改判".to_string(),
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.redo(cx))),
            ))
            .child(clickable(
                "toolbar-rescan",
                Button::new("rescan")
                    .label(tr("重新扫描"))
                    .ghost()
                    .disabled(self.roots.is_empty() || self.scanning)
                    .on_click(cx.listener(|this, _, _, cx| this.start_scan(cx))),
            ))
            .into_any_element()
    }

    // ── 扫描 dock / 过期 / 中止 ────────────────────────────────────────

    /// 扫描中切到结果页时的 38 px 单行 dock：进度不消失，也不占掉半屏。
    pub(super) fn render_scan_dock(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let pct = self.scan_percent();
        let stage = self
            .stage
            .map(|s| tr(s.label()).to_string())
            .unwrap_or_else(|| tr("准备中").to_string());
        h_flex()
            .id("scan-dock")
            .w_full()
            .h(px(38.))
            .flex_shrink_0()
            .px_4()
            .gap_3()
            .items_center()
            .border_b_1()
            .border_color(t.border)
            .bg(t.muted)
            .child(div().text_xs().child(stage))
            .child(
                ProgressBar::new(pct)
                    .width(160.)
                    .height(4.)
                    .track(t.background)
                    .fill(t.primary),
            )
            .child(
                div()
                    .text_xs()
                    .child(format!("{:.0}%", pct * 100.)),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child(format!("已出 {} 组", self.groups.len())),
            )
            .child(div().flex_1())
            .child(
                div()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child(tr("结果仍在增长，列表持续更新")),
            )
            .child(clickable(
                "dock-back",
                Button::new("dock-back-btn")
                    .label(tr("返回扫描详情"))
                    .ghost()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.page = Page::Progress;
                        cx.notify();
                    })),
            ))
            .into_any_element()
    }

}
