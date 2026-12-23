//! 结果页顶部：页签与排序、搜索框、扫描 dock（重扫 / 配置快照）。
//!
//! 工具条在窄窗口下**按优先级让位**，不硬裁：右侧的撤销 / 重做 / 重新扫描
//! 永不收缩（宁可少一条摘要，也不能让按钮被切掉半截）；搜索框保持可用，
//! 原型 230 px 不够时收到 150 px 的下限；先让位的是「用时 · 读取」这句摘要，
//! 再是页签里的组数（分组列表头上有同一份数字），最后才动搜索框宽度。
//! 取舍只认实测文案宽度（[`text_w`]），中英文长度差一截也不会算错。

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::design::{control, fs, radius};
use crate::app::*;
use crate::i18n::t as tr;
use crate::i18n::tf;
use crate::state::*;

/// 工具条定高（原型 `.rtoolbar` 的 46 px）。
const TB_H: f32 = 46.;
/// 左右内边距（px_4）与块间距（gap_3）。
const TB_PAD_X: f32 = 16.;
const TB_GAP: f32 = 12.;
/// 搜索框原型 230 px；窄窗口下最多收到 150 px —— 再窄连占位符都放不下，
/// 输入框也就失去意义了。
const SEARCH_W: f32 = 230.;
const SEARCH_MIN_W: f32 = 150.;
/// 页签自身的内边距、标签与组数之间的间距。
const TAB_PAD_X: f32 = 12.;
const TAB_GAP: f32 = 6.;
/// 按钮文案之外的余量（XSmall 档左右各 4 px，再留 2 px 兜底）。
const BTN_CHROME: f32 = 10.;
/// 单块兜底余量：文本节点各自向上取整，排版宽度会比实测窄 1–2 px。
const SLACK: f32 = 1.5;
/// 排版误差的安全余量：按钮 / 页签的实测值与真实排版哪怕差一两像素，
/// 也不能把右边框顶出去，所以算搜索框宽度时先扣掉这点。
const SAFETY: f32 = 6.;

impl AppState {
    /// 组列表表头：原型是 `按可释放空间 ▾` 的可点开下拉菜单，不是分段控件。
    pub(super) fn render_groups_head(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let current = self.results.sort;
        let this = cx.entity();
        let count = self.count_tab(self.results.tab);
        // 用组件库的 DropdownMenu + PopupMenu：按钮自带箭头，菜单项带选中勾与键盘焦点。
        let sort_button = Button::new("sort-btn")
            .ghost()
            .xsmall()
            .h(px(24.))
            .px(px(6.))
            .label(tr(current.button_label()))
            .dropdown_caret(true)
            .dropdown_menu(move |menu, _, _| {
                SortKey::ALL.iter().fold(menu, |menu, &key| {
                    let this = this.clone();
                    menu.item(
                        PopupMenuItem::new(tr(key.label()))
                            .checked(key == current)
                            .on_click(move |_, _, cx| {
                                this.update(cx, |s, cx| s.set_sort(key, cx));
                            }),
                    )
                })
            });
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
            .child(clickable("sort-btn-wrap", sort_button))
            .child(div().flex_1())
            .child(
                div()
                    .flex_shrink_0()
                    .text_size(px(fs::XS))
                    .text_color(tokens(cx).muted_foreground)
                    .child(tf("{} 组", &[&count])),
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
            .text_size(px(fs::XS))
            // 原型 `.groups-foot` 是 11 px 字号 + 行高 1.45：行高必须写死，
            // 否则组件默认行高（≈1.7em）会把 33 px 的脚注撑到 36 px。
            .line_height(px(15.95))
            .text_color(t.faint)
            .child(tf("显示 {} 组 · 继续滚动加载", &[&count]))
            .into_any_element()
    }

    // ── 工具条 ─────────────────────────────────────────────────────────

    /// 搜索框在窗口创建时就初始化：`InputState::new` 需要 `Window`，
    /// 放到渲染里创建会踩"渲染期间建实体"的坑。
    pub(crate) fn init_search(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        if let Some(s) = &self.results.search {
            return s.clone();
        }
        let input = cx
            .new(|cx| InputState::new(window, cx).placeholder(tr("筛选文件名或路径").to_string()));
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

    pub(crate) fn render_toolbar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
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
        let read = human(
            self.scan_read_bytes()
                .max(self.stats.prefix_bytes + self.stats.full_bytes),
        );
        // 摘要文案先拼出来：它的宽度决定它自己让不让位。
        let elapsed_text = tf("用时 {} · 读取 {}", &[&elapsed, &read]);
        let this = cx.entity();
        // 原型 `#tabs`：灰轨道（--surface-2）+ 2 px 内边距 + 6 px 圆角，里面是 26 px 的
        // 白药丸（选中项），轨道总高 30 px。组件库的 `TabBar` 只有 24 px 高、也没有
        // 白药丸，套上去差 6 px，所以这里按原型自建，选中态用 `set_tab` 维持原行为。
        let counts: Vec<usize> = ResultTab::ALL
            .iter()
            .map(|tab| self.count_tab(*tab))
            .collect();
        let banner = self.banner.clone();

        // 宽度与取舍：工具条铺满页面列（窗口宽 - 导航 - 左右内边距）。
        let widths = ToolbarWidths {
            inner: (self.frame.0 - NAV_W - TB_PAD_X * 2. - SAFETY).max(0.),
            tabs_full: tabs_w(window, &counts, true),
            tabs_short: tabs_w(window, &counts, false),
            elapsed: text_w(window, &elapsed_text, fs::SM, FontWeight::NORMAL) + SLACK,
            banner: banner
                .as_ref()
                .map(|b| text_w(window, b, fs::SM, FontWeight::NORMAL) + 16. + SLACK)
                .unwrap_or(0.),
            buttons: btn_w(window, &tr("撤销"))
                + btn_w(window, &tr("重做"))
                + btn_w(window, &tr("重新扫描")),
        };
        let fit = widths.fit(banner.is_some());
        let tabs = h_flex()
            .id("result-tabs")
            .test_support()
            .flex_shrink_0()
            .items_center()
            .gap(px(control::TAB_TRACK_PAD))
            .p(px(control::TAB_TRACK_PAD))
            .rounded(px(radius::MD))
            .bg(t.muted)
            .children(ResultTab::ALL.iter().enumerate().map(|(ix, &tab)| {
                let on = ix == sel;
                let this = this.clone();
                let n = counts[ix];
                h_flex()
                    .id(("result-tab", ix))
                    .test_support()
                    .aria_label(tab.label())
                    .h(px(control::TAB_H))
                    .px(px(TAB_PAD_X))
                    .gap(px(TAB_GAP))
                    .items_center()
                    .rounded(px(radius::SM))
                    .when(on, |el| el.bg(t.surface))
                    .child(
                        div()
                            .text_size(px(control::TAB_FS))
                            .text_color(if on { t.foreground } else { t.muted_foreground })
                            .when(on, |d| d.font_weight(FontWeight::SEMIBOLD))
                            .child(tr(tab.label())),
                    )
                    // 组数是次要信息（分组列表头上有同一份），窄窗口下它先让位。
                    .when(fit.counts, |el| {
                        el.child(
                            div()
                                .text_size(px(control::TAB_COUNT_FS))
                                .text_color(t.muted_foreground)
                                .child(tf("{} 组", &[&n])),
                        )
                    })
                    .on_click(move |_, _, cx| {
                        this.update(cx, |s, cx| s.set_tab(tab, cx));
                    })
            }));

        // 左组：页签 +（有空间时）用时摘要 +（有空间时）状态标签。
        let mut left = h_flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(TB_GAP))
            .child(tabs);
        if fit.elapsed {
            left = left.child(
                div()
                    .flex_shrink_0()
                    .text_size(px(fs::SM))
                    .text_color(t.muted_foreground)
                    .child(elapsed_text),
            );
        }
        if fit.banner {
            if let Some(chip) = banner {
                left = left.child(StatusTag::new(chip).pad(8., 2.).radius(4.));
            }
        }

        // 右组：搜索框 + 三个动作按钮。按钮不收缩，搜索框按实测宽度给。
        let right = h_flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(TB_GAP))
            .child(clickable(
                "filter-input",
                Input::new(&input).w(px(fit.search)).h(px(28.)),
            ))
            .child(clickable(
                "toolbar-undo",
                Button::new("toolbar-undo-btn")
                    .label(tr("撤销"))
                    .ghost()
                    .xsmall()
                    .h(px(26.))
                    .disabled(self.history.is_empty())
                    .tooltip(match self.history.last() {
                        Some(step) => tf("撤销：{}", &[&step.label]),
                        None => tr("没有可撤销的改判").to_string(),
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.undo(cx))),
            ))
            .child(clickable(
                "toolbar-redo",
                Button::new("toolbar-redo-btn")
                    .label(tr("重做"))
                    .ghost()
                    .xsmall()
                    .h(px(26.))
                    .disabled(self.redo.is_empty())
                    .tooltip(match self.redo.last() {
                        Some(step) => tf("重做：{}", &[&step.label]),
                        None => tr("没有可重做的改判").to_string(),
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.redo(cx))),
            ))
            .child(clickable(
                "toolbar-rescan",
                Button::new("rescan")
                    .label(tr("重新扫描"))
                    .ghost()
                    .xsmall()
                    .h(px(26.))
                    .disabled(self.roots.is_empty() || self.scanning)
                    .on_click(cx.listener(|this, _, _, cx| this.start_scan(cx))),
            ));

        h_flex()
            .id("results-toolbar")
            .test_support()
            .w_full()
            .min_h_0()
            .flex_shrink_0()
            .overflow_hidden()
            .h(px(TB_H))
            .px(px(TB_PAD_X))
            .gap(px(TB_GAP))
            .items_center()
            .border_b_1()
            .border_color(t.border)
            .bg(t.surface)
            .child(left)
            .child(div().flex_1().min_w_0())
            .child(right)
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
            // 原型 `.dock`：--primary-soft 底、38 高、12 号字。
            .bg(t.primary_soft)
            .text_size(px(fs::SM))
            .child(div().child(stage))
            .child(
                ProgressBar::new(pct)
                    .width(180.)
                    .height(3.)
                    .track(t.background)
                    .fill(t.primary),
            )
            .child(
                div()
                    .text_color(t.muted_foreground)
                    .child(format!("{:.0}%", pct * 100.)),
            )
            .child(
                div()
                    .text_color(t.muted_foreground)
                    .child(tf("已出 {} 组", &[&self.groups.len()])),
            )
            .child(div().flex_1())
            .child(
                div()
                    .text_size(px(fs::XS))
                    .text_color(t.faint)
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

/// 工具条各段的**实测**宽度（DIP）。
struct ToolbarWidths {
    /// 左右内边距之间的可用宽度。
    inner: f32,
    /// 页签轨道（带组数 / 只有标签）。
    tabs_full: f32,
    tabs_short: f32,
    /// 「用时 · 读取」摘要。
    elapsed: f32,
    /// 状态标签（没有时不占位）。
    banner: f32,
    /// 撤销 + 重做 + 重新扫描（不含与搜索框之间的间距）。
    buttons: f32,
}

/// 这一档排下来留下哪些块、搜索框多宽。
#[derive(Clone, Copy, Debug)]
struct ToolbarFit {
    elapsed: bool,
    counts: bool,
    banner: bool,
    search: f32,
}

impl ToolbarWidths {
    /// 左组 + 间距 + 右组的总宽。
    fn total(&self, fit: &ToolbarFit) -> f32 {
        let tabs = if fit.counts {
            self.tabs_full
        } else {
            self.tabs_short
        };
        let mut left = tabs;
        if fit.elapsed {
            left += TB_GAP + self.elapsed;
        }
        if fit.banner {
            left += TB_GAP + self.banner;
        }
        // 右组内部：搜索框 + 三个按钮 + 它们之间的三个间距。
        let right = fit.search + self.buttons + 3. * TB_GAP;
        left + 2. * TB_GAP + right
    }

    /// 按优先级挑选「留下哪些块」后，再按剩余空间给搜索框定宽。
    ///
    /// 页签标签与右侧按钮永不消失；其余三块的取舍顺序是
    /// 状态标签（删完文件的回执，页面上唯一的确认）>
    /// 页签组数（分组列表头有同一份数字）>
    /// 「用时 · 读取」（进度页也有一份）。
    /// 搜索框只在三者都让完还排不下时才从 230 收到 150，绝不窄过下限。
    fn fit(&self, has_banner: bool) -> ToolbarFit {
        // 候选按「信息量」从多到少排，让位顺序固定为：摘要 → 组数 → 状态标签。
        const ORDER: [(bool, bool, bool); 6] = [
            (true, true, true),
            (false, true, true),
            (false, false, true),
            (true, true, false),
            (false, true, false),
            (false, false, false),
        ];
        let mut chosen = (false, false, false);
        for (elapsed, counts, banner) in ORDER {
            if banner && !has_banner {
                continue;
            }
            let fit = ToolbarFit {
                elapsed,
                counts,
                banner,
                search: SEARCH_W,
            };
            if self.total(&fit) <= self.inner {
                chosen = (elapsed, counts, banner);
                break;
            }
        }
        let base = self.total(&ToolbarFit {
            elapsed: chosen.0,
            counts: chosen.1,
            banner: chosen.2,
            search: 0.,
        });
        ToolbarFit {
            elapsed: chosen.0,
            counts: chosen.1,
            banner: chosen.2,
            search: (self.inner - base).clamp(SEARCH_MIN_W, SEARCH_W),
        }
    }
}

/// 页签轨道宽度：每页 `12 + 文案 + 6 + 组数 + 12`，轨道另有 2 px 内边距与 2 px 间隔。
fn tabs_w(window: &Window, counts: &[usize], with_count: bool) -> f32 {
    let inner: f32 = ResultTab::ALL
        .iter()
        .zip(counts)
        .map(|(tab, n)| {
            let label = tr(tab.label());
            TAB_PAD_X * 2.
                + text_w(window, &label, control::TAB_FS, FontWeight::NORMAL)
                + if with_count {
                    TAB_GAP
                        + text_w(
                            window,
                            &tf("{} 组", &[n]),
                            control::TAB_COUNT_FS,
                            FontWeight::NORMAL,
                        )
                } else {
                    0.
                }
                + SLACK
        })
        .sum();
    control::TAB_TRACK_PAD * 2.
        + control::TAB_TRACK_PAD * (ResultTab::ALL.len() as f32 - 1.)
        + inner
}

/// 按钮宽度：文案（XSmall 档 12 号）+ 内边距与兜底余量。
fn btn_w(window: &Window, label: &str) -> f32 {
    text_w(window, label, fs::SM, FontWeight::NORMAL) + BTN_CHROME
}

#[cfg(test)]
mod tests {
    // 只取用到的几项：`use super::*` 会把 `gpui::test` 一起带进来，
    // 把内建的 `#[test]` 盖掉（属性宏展开成异步用例，直接撞递归上限）。
    use super::{SEARCH_MIN_W, SEARCH_W, ToolbarFit, ToolbarWidths};
    use crate::app::NAV_W;

    /// 三档要验收的窗口尺寸（与验收口径一致）与工具条可用宽度。
    fn viewports() -> Vec<(f32, f32)> {
        [1024., 1280., 1440.]
            .into_iter()
            .map(|w| (w, w - NAV_W - 32. - 6.))
            .collect()
    }

    /// 实测宽度快照（引擎实测 + 兜底余量，取自 1024/1280 两种语言的实际排版）。
    fn widths(inner: f32, en: bool, banner: bool) -> ToolbarWidths {
        let (tabs_full, tabs_short, elapsed, banner_w, buttons) = if en {
            (538., 385., 172., 268., 151.)
        } else {
            (324., 243., 190., 330., 144.)
        };
        ToolbarWidths {
            inner,
            tabs_full,
            tabs_short,
            elapsed,
            banner: if banner { banner_w } else { 0. },
            buttons,
        }
    }

    fn check(w: &ToolbarWidths, fit: &ToolbarFit, case: &str) {
        let total = w.total(fit);
        assert!(
            total <= w.inner + 0.01,
            "{case} 排不下：total={total} inner={} fit={fit:?}",
            w.inner
        );
        assert!(
            fit.search >= SEARCH_MIN_W - 0.01,
            "{case} 搜索框窄过可用下限：{fit:?}"
        );
    }

    #[test]
    fn toolbar_fits_every_viewport_and_language() {
        for (frame_w, inner) in viewports() {
            for en in [false, true] {
                for banner in [false, true] {
                    let w = widths(inner, en, banner);
                    let fit = w.fit(banner);
                    check(&w, &fit, &format!("{frame_w} en={en} banner={banner}"));
                }
            }
        }
    }

    #[test]
    fn secondary_blocks_yield_before_search() {
        // 1024 中文：摘要让位，页签仍带组数，搜索框回到原型 230。
        let (_, inner) = viewports()[0];
        let w = widths(inner, false, false);
        let fit = w.fit(false);
        assert!(!fit.elapsed, "{fit:?}");
        assert!(fit.counts, "{fit:?}");
        assert!((fit.search - SEARCH_W).abs() < 0.01, "{fit:?}");

        // 1024 英文：页签只留标签，搜索框仍不窄于下限。
        let w = widths(inner, true, false);
        let fit = w.fit(false);
        assert!(!fit.elapsed && !fit.counts, "{fit:?}");
        assert!(fit.search >= SEARCH_MIN_W, "{fit:?}");

        // 1440 英文带状态标签（删完文件的回执）：回执留、摘要与组数让位。
        let (_, inner) = viewports()[2];
        let w = widths(inner, true, true);
        let fit = w.fit(true);
        assert!(fit.banner, "{fit:?}");
        assert!(!fit.elapsed, "{fit:?}");

        // 1280 中文带状态标签：回执照样放得下，只是先让摘要与组数。
        let (_, inner) = viewports()[1];
        let w = widths(inner, false, true);
        let fit = w.fit(true);
        assert!(fit.banner, "{fit:?}");
    }
}
