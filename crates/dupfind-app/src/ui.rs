//! 界面：导航壳 + 四页 + 底部执行条。
//!
//! 结构与原型一致：左侧 WinUI 式图标导航（56 px），右侧是页头 + 内容。
//! 页头定高 104 px，卡片从同一条基线开始 —— 切页不跳，见设计文档 §4。

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::i18n::t as tr;
use crate::state::{human, AppState, CompareMode, GroupRow, Page, SortKey};
use dupfind_core::{Confirm, Stage};
mod cache;
mod compare;
mod layout;
mod progress;
mod results;
mod setup;

pub(crate) use layout::Layout;

const PAGE_HEAD: f32 = 104.;
const NAV_W: f32 = 56.;
const NAV_W_WIDE: f32 = 186.;
const LIST_W: f32 = 308.;
const PREVIEW_W: f32 = 372.;
const BAR_H: f32 = 56.;
const RULE_BAR_H: f32 = 43.;

impl Render for AppState {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        // 两个坑叠在一起：
        // ① `Window::bounds()` 是**物理像素**，`px()` 是 DIP，200% 缩放下不除 scale 会把 1780 当 1780 DIP；
        // ② `bounds()` 是含标题栏的外框，`viewport_size()` 才是客户区。
        // 各平台对 viewport 的单位并不统一（本机 Windows 给的是物理像素），
        // 所以拿外框 DIP 当尺子：viewport 明显大于外框就说明它没除 scale。
        let scale = window.scale_factor();
        let outer = window.bounds().size;
        let outer_dip = (
            f32::from(outer.width) / scale,
            f32::from(outer.height) / scale,
        );
        let vp = window.viewport_size();
        let (mut vw, mut vh) = (f32::from(vp.width), f32::from(vp.height));
        if vw > outer_dip.0 + 1. || vh > outer_dip.1 + 1. {
            vw /= scale;
            vh /= scale;
        }
        let f = (vw.min(outer_dip.0), vh.min(outer_dip.1));
        if std::env::var("DUP_DEBUG").is_ok() && self.debug_once == false {
            self.debug_once = true;
            let _ = std::fs::write(
                std::env::temp_dir().join("dupfind-geom.txt"),
                format!(
                    "scale={scale} outer_px={:?}x{:?} outer_dip={:?}x{:?} vp_raw={:?}x{:?} -> frame={:?}x{:?}\n",
                    outer.width, outer.height, outer_dip.0, outer_dip.1,
                    vp.width, vp.height, f.0, f.1
                ),
            );
        }
        if (self.frame.0 - f.0).abs() > 0.5 || (self.frame.1 - f.1).abs() > 0.5 {
            self.frame = f;
        }
        // 窗口根 = 一列：上"导航 + 页面"，下执行条。
        // 执行条是**根的子项**，高度由窗口决定，不参与页面内部任何弹性分配——
        // 之前它挂在页面里，页面一旦比窗口高就被顶出去，怎么调像素都治不好。
        let show_bar = matches!(self.page, Page::Results) && self.compare.is_none();
        let _ = show_bar;
        // 行用 flex_1 + overflow_hidden：`overflow: hidden` 会把 flex 子项的自动最小尺寸
        // 变成 0，行才肯收缩，执行条才留得住空间（只写 min_h_0 不够，子项仍按内容顶）。
        let shell = v_flex()
            .size_full()
            .min_h_0()
            .bg(t.background)
            .text_color(t.foreground)
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .w_full()
                    .min_w_0()
                    .items_stretch()
                    .child(self.render_nav(cx))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .overflow_hidden()
                            .child(self.render_page(cx)),
                    ),
            )
;


        // 执行前确认（dry-run）：盖在整页上，不参与主布局，所以不会引起任何抖动。
        if self.confirm_execute {
            let overlay = self.render_confirm(cx);
            return div()
                .relative()
                .size_full()
                .min_h_0()
                .child(shell)
                .child(overlay)
                .into_any_element();
        }
        shell.into_any_element()
    }
}

impl AppState {
    /// 执行前的 dry-run 确认层：把"要删多少、留多少、能省多少"先摊开给用户看。
    fn render_confirm(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let delete_n = self.delete_paths().len();
        let bytes = self.pending_bytes();
        let keep_n: usize = self.groups.iter().map(|g| g.files.len()).sum::<usize>() - delete_n;
        let protected = self.protected.len();

        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui::rgba(0x00000099))
            .child(
                v_flex()
                    .w(px(420.))
                    .gap_3()
                    .p_5()
                    .rounded(px(10.))
                    .bg(t.surface)
                    .border_1()
                    .border_color(t.border_strong)
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr("执行前确认")),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(t.muted_foreground)
                            .child(tr("下面是这次要执行的结果，确认后才会动文件。")),
                    )
                    .child(
                        v_flex()
                            .gap_1()
                            .p_3()
                            .rounded(px(8.))
                            .bg(t.muted)
                            .child(kv(cx, "移入回收站", format!("{} 个文件", delete_n)))
                            .child(kv(cx, "保留", format!("{} 个文件", keep_n)))
                            .child(kv(cx, "可释放", human(bytes)))
                            .child(kv(cx, "保护区不动", format!("{} 个", protected))),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(t.muted_foreground)
                            .child(tr("删除是移入回收站，可以还原；不会永久删除。")),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .justify_end()
                            .child(
                                Button::new("confirm-cancel")
                                    .label(tr("取消"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_execute = false;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("confirm-ok")
                                    .label(format!("确认移入回收站 · {}", delete_n))
                                    .primary()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_execute = false;
                                        this.execute(cx);
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn nav_icon(page: Page) -> &'static str {
        match page {
            Page::Setup => "设置",
            Page::Progress => "进度",
            Page::Results => "结果",
            Page::Cache => "缓存",
        }
    }

    /// 导航当前占用宽度（折叠 56 / 展开 186）。
    pub(crate) fn nav_w(&self) -> f32 {
        if self.rail_wide { NAV_W_WIDE } else { NAV_W }
    }

    /// 左侧导航（原型里的 WinUI NavigationView）：顶部品牌、中间条目、底部说明。
    /// 折叠 56 / 展开 186，与 `design/prototype.html` 的 `.rail` 一致；
    /// 条目用组件库的 `Button` 承担 hover / 按下的状态，只由外层提供选中底色。
    fn render_nav(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let wide = self.rail_wide;
        let w = if wide { NAV_W_WIDE } else { NAV_W };

        let mut items = v_flex().w_full().gap_0p5().mt_3();
        for (ix, page) in Page::ALL.into_iter().enumerate() {
            let active = self.page == page;
            items = items.child(
                div()
                    .w_full()
                    .h(px(34.))
                    .rounded(px(6.))
                    .px_2()
                    .flex()
                    .items_center()
                    .gap_2()
                    .overflow_hidden()
                    .when(active, |el| el.bg(t.muted))
                    .hover(|s| s.bg(t.muted))
                    .child(
                        div()
                            .w(px(20.))
                            .flex_shrink_0()
                            .text_xs()
                            .text_color(if active { t.primary } else { t.muted_foreground })
                            .child(div().child(Self::nav_icon(page))),
                    )
                    .when(wide, |el| {
                        el.child(
                            div()
                                .text_sm()
                                .text_color(if active { t.foreground } else { t.muted_foreground })
                                .truncate()
                                .child(tr(page.title())),
                        )
                    })
                    // 整行都可点：Button 只负责键盘/按下反馈，点击交给这一层，
                    // 免得折叠态下按钮宽度受限点不中。
                    .id(("nav", ix))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.page = page;
                        cx.notify();
                    })),
            );
        }

        v_flex()
            .w(px(w))
            .flex_shrink_0()
            .h_full()
            .min_h_0()
            .px_2()
            .py_2()
            .gap_1()
            .bg(t.surface)
            .border_r_1()
            .border_color(t.border)
            .child(
                h_flex()
                    .id("rail-toggle")
                    .h(px(32.))
                    .flex_shrink_0()
                    .items_center()
                    .gap_2()
                    .px_1()
                    .rounded(px(6.))
                    .hover(|s| s.bg(t.muted))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.rail_wide = !this.rail_wide;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w(px(24.))
                            .h(px(24.))
                            .rounded(px(6.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(t.primary)
                            .text_color(t.primary_fg)
                            .text_xs()
                            .child("重"),
                    )
                    .when(wide, |el| {
                        el.child(
                            div()
                                .text_sm()
                                .child(tr("重影")),
                        )
                    }),
            )
            .child(items)
            .child(div().flex_1())
            .when(wide, |el| {
                el.child(
                    div()
                        .px_2()
                        .pb_1()
                        .text_xs()
                        .text_color(t.muted_foreground)
                        .child(tr("结果来自本地索引，不上传。删除只进回收站。")),
                )
            })
            .into_any_element()
    }

    fn render_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        if matches!(self.page, Page::Results) && self.compare.is_some() {
            return self.render_compare(cx);
        }
        match self.page {
            Page::Setup => self.render_setup(cx),
            Page::Progress => self.render_progress(cx),
            Page::Results => self.render_results(cx),
            Page::Cache => self.render_cache(cx),
        }
    }

    fn page_head(&self, cx: &mut Context<Self>, chip: Option<String>) -> AnyElement {
        let t = tokens(cx);
        // 定高 104：状态芯片跟 hint 同一行右对齐，绝不另起一行把页头撑破。
        let mut hint_row = h_flex()
            .w_full()
            .min_w_0()
            .gap_3()
            .items_center()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .text_color(t.muted_foreground)
                    .child(tr(self.page.hint())),
            );
        if let Some(chip) = chip {
            hint_row = hint_row.child(
                div()
                    .flex_shrink_0()
                    .px_2()
                    .py_1()
                    .rounded(px(6.))
                    .bg(t.muted)
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child(chip),
            );
        }
        v_flex()
            .h(px(PAGE_HEAD))
            .min_h_0()
            .flex_shrink_0()
            .overflow_hidden()
            .justify_center()
            .px_6()
            .gap_1()
            .border_b_1()
            .border_color(t.border)
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr(self.page.title())),
            )
            .child(hint_row)
            .into_any_element()
    }

    fn card(&self, cx: &mut Context<Self>, title: &'static str) -> gpui::Div {
        let t = tokens(cx);
        v_flex()
            .min_w_0()
            .gap_3()
            .p_4()
            .rounded(px(10.))
            .bg(t.surface)
            .border_1()
            .border_color(t.border)
            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(tr(title)))
    }

    // ── 扫描设置 ───────────────────────────────────────────────────────

    pub fn selected_group(&self) -> Option<&GroupRow> {
        self.groups.get(self.selected)
    }

    fn focus_path(&self) -> Option<PathBufLite> {
        let g = self.selected_group()?;
        let f = g.files.get(self.focus_file.min(g.files.len().saturating_sub(1)))?;
        Some(PathBufLite {
            path: f.path.clone(),
            is_image: f.is_image(),
        })
    }

    fn render_sort_row(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        // 排序管的是"组"的先后，所以它属于组列表的表头，不属于规则栏。
        // 放规则栏那一行在 890 DIP 宽度下必被挤出去，还占高度。
        h_flex()
            .w(px(Layout::with_nav(self.frame.0, self.frame.1, self.nav_w()).content_w))
            .h(px(Layout::with_nav(self.frame.0, self.frame.1, self.nav_w()).sort_h))
            .min_h_0()
            .flex_shrink_0()
            .overflow_hidden()
            .pl_4()
            .pr_3()
            .gap_3()
            .gap_1()
            .items_center()
            .border_b_1()
            .border_color(t.border)
            .child(
                div()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .mr_1()
                    .child(tr("排序")),
            )
            // 排序用组件库的分段 TabBar：选中态、hover、键盘焦点都由组件负责，
            // 不再自己拼 chip（自己拼的那版在窄宽度下会和"排序"标签挤在一起）。
            .child({
                let this = cx.entity();
                let sel = SortKey::ALL
                    .iter()
                    .position(|&k| k == self.sort)
                    .unwrap_or(0);
                TabBar::new("sort-tabs")
                    .segmented()
                    .selected_index(sel)
                    .children(SortKey::ALL.iter().map(|k| Tab::new().label(tr(k.label()))))
                    .on_click(move |ix, _w, cx| {
                        let key = SortKey::ALL[(*ix).min(SortKey::ALL.len() - 1)];
                        this.update(cx, |s, cx| s.set_sort(key, cx));
                    })
            })
            .into_any_element()
    }

    fn render_rule_bar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let chips = ["① 名字更短优先", "② 无副本标记优先", "③ 保护区不删"];

        let mut bar = h_flex()
            .h(px(RULE_BAR_H))
            .min_h_0()
            .flex_shrink_0()
            .overflow_hidden()
            .px_4()
            .gap_2()
            .items_center()
            .border_b_1()
            .border_color(t.border)
            .child(
                div()
                    .text_xs()
                    .text_color(t.muted_foreground)
                    .child(tr("保留规则")),
            );

        for c in chips {
            bar = bar.child(
                div()
                    .px_2()
                    .py_1()
                    .rounded(px(6.))
                    .bg(t.muted)
                    .border_1()
                    .border_color(t.border)
                    .text_xs()
                    .text_color(t.foreground)
                    .child(c),
            );
        }

        bar = bar.child(div().flex_1()).child(
            div()
                .text_xs()
                .text_color(t.muted_foreground)
                .child(tr("排序在组列表上方")),
        );

        bar.into_any_element()
    }

    fn render_action_bar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let delete_n = self.delete_paths().len();
        let bytes = self.pending_bytes();
        let groups = self.groups.len();
        let keep_n: usize = self.groups.iter().map(|g| g.files.len()).sum::<usize>() - delete_n;

        // 890 级别宽度下，槽位 + 5 个按钮 + 4 个统计块放不下：先牺牲改判痕迹槽位。
        let l = Layout::with_nav(self.frame.0, self.frame.1, self.nav_w());
        let avail = l.content_w;
        let slot_w = l.slot_w;
        h_flex()
            // 执行条在导航右侧的页面列里，所以宽度要减掉导航，否则最右按钮被切掉。
            .w(px(avail))
            .h(px(BAR_H))
            .min_h_0()
            .flex_shrink_0()
            .overflow_hidden()
            .px_3()
            .gap_2()
            .items_center()
            .border_t_1()
            .border_color(t.border)
            .bg(t.surface)
            // 统计块：占据中间弹性空间。窗口窄时优先压缩它，
            // 右侧按钮用 flex_shrink_0 锚住，绝不会被挤出窗口。
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .gap_3()
                    .child(stat(cx, "组", groups.to_string()))
                    .child(stat(cx, "待删", delete_n.to_string()))
                    .child(stat(cx, "保留", keep_n.to_string()))
                    .child(stat(cx, "可释放", human(bytes))),
            )
            // 改判槽位：定宽，最近一次改判的痕迹落在这里，不挤动任何一行。
            .child(
                h_flex()
                    .w(px(slot_w))
                    .flex_shrink_0()
                    .h_full()
                    .items_center()
                    .child(
                        div()
                            .text_xs()
                            .text_color(t.muted_foreground)
                            .truncate()
                            .child(match self.last_action.as_deref() {
                                Some(a) => a.to_string(),
                                None => "尚无改判".to_string(),
                            }),
                    ),
            )
            .child(div().w(px(8.)).flex_shrink_0())
            .child(
                Button::new("restore-rules")
                    .label(tr("重判"))
                    .on_click(cx.listener(|this, _, _, cx| this.restore_rules(cx))),
            )
            .child(
                Button::new("undo")
                    .label(tr("撤销"))
                    .on_click(cx.listener(|this, _, _, cx| this.undo(cx))),
            )
            .child(
                Button::new("redo")
                    .label(tr("重做"))
                    .on_click(cx.listener(|this, _, _, cx| this.redo(cx))),
            )
            .child(
                Button::new("keep-all")
                    .label(tr("全部保留"))
                    .on_click(cx.listener(|this, _, _, cx| this.keep_all(cx))),
            )
            .child(
                Button::new("execute")
                    .label(format!("移入回收站 · {}", delete_n))
                    .on_click(cx.listener(|this, _, _, cx| {
                        // 不直接删：先弹 dry-run 确认层，确认后才执行。
                        this.confirm_execute = true;
                        cx.notify();
                    })),
            )
            .into_any_element()
    }
}

struct PathBufLite {
    path: std::path::PathBuf,
    is_image: bool,
}

/// 语义色的**拷贝**快照，全部取自组件库主题（`cx.theme()`）。
///
/// 为什么拷贝而不是每次 `cx.theme()`：
/// 它借的是 `&mut Context`，留成局部变量后所有 `cx.listener(...)` 都撞借用检查。
/// 为什么不再自己写 hex：浅色/深色、圆角、字体缩放都归组件的 Theme 管，
/// 应用侧再存一套色板就等于把两套主题系统并起来，永远对不齐。
#[derive(Clone, Copy)]
#[allow(dead_code)] // 调色板按原型整体搬运，个别颜色留给后续区块
struct Tokens {
    /// --bg 页面底色
    background: Hsla,
    /// --surface 卡片
    surface: Hsla,
    /// --surface-2 次级块 / hover
    muted: Hsla,
    /// --fg
    foreground: Hsla,
    /// --muted
    muted_foreground: Hsla,
    /// --border
    border: Hsla,
    /// --border-strong
    border_strong: Hsla,
    /// --primary
    primary: Hsla,
    /// --primary-fg
    primary_fg: Hsla,
    /// --danger
    danger: Hsla,
    /// --success
    success: Hsla,
    /// --warn
    warn: Hsla,
    /// --sel 选中行
    sel: Hsla,
}

fn c(_hex: u32) -> Hsla {
    unreachable!("色板已改为主题 token，不再有字面色值")
}

/// 一次性把主题语义 token 摊成值快照。浅色/深色由 `ThemeMode` 决定，
/// 应用侧不判断模式、也不持有第二套色板。
fn tokens(cx: &App) -> Tokens {
    use gpui_kit::component::ActiveTheme as _;
    let th = cx.theme();
    Tokens {
        background: th.background,
        // 卡片 = 分组容器，用主题的 group_box 表面，而不是自己调一个近似灰。
        surface: th.group_box,
        muted: th.muted,
        foreground: th.foreground,
        muted_foreground: th.muted_foreground,
        border: th.border,
        border_strong: th.border,
        primary: th.primary,
        primary_fg: th.primary_foreground,
        danger: th.danger,
        success: th.success,
        warn: th.warning,
        sel: th.selection,
    }
}

/// 底部执行条的单个统计块：标签在上、数值在下，宽度由父级定宽控制。
fn stat(cx: &mut Context<AppState>, label: &'static str, value: String) -> AnyElement {
    let t = tokens(cx);
    v_flex()
        .gap_0p5()
        .child(
            div()
                .text_xs()
                .text_color(t.muted_foreground)
                .child(tr(label)),
        )
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(value),
        )
        .into_any_element()
}

fn kv(cx: &mut Context<AppState>, key: &'static str, value: impl Into<SharedString>) -> AnyElement {
    let t = tokens(cx);    h_flex()
        .justify_between()
        .child(div().text_xs().text_color(t.muted_foreground).child(tr(key)))
        .child(div().text_sm().child(value.into()))
        .into_any_element()
}

fn short_hash(h: &[u8; 32]) -> String {    let mut s = String::new();
    for b in &h[..8] {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

fn stage_index(s: Stage) -> usize {
    match s {
        Stage::Enumerate => 0,
        Stage::Prefix => 1,
        Stage::Full => 2,
        Stage::Verify => 3,
    }
}