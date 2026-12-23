//! 自绘标题栏：整条 36 px，左侧品牌（与导航同宽），右侧最小化 / 最大化还原 / 关闭。
//!
//! 为什么自己画：系统标题栏是白底 + 系统字体 + 系统按钮色，和页面的深色壳
//! 拼在一起就是一条割裂的白条；自绘后标题栏和页面共用同一套语义色，
//! 深浅主题切换时没有第二套颜色要追。
//!
//! 交互全部走平台原生能力，而不是自己模拟：
//! - 拖拽移动 / 双击最大化 / Aero 贴靠：给拖拽区标 [`WindowControlArea::Drag`]，
//!   Windows 把这块当 HTCAPTION，移动、双击、贴边分屏都由系统做；
//! - 三个按钮标 [`WindowControlArea::Min`] / [`Max`] / [`Close`]，
//!   点下去是系统的最小化 / 最大化还原 / 关闭（带系统动画与 Alt+Tab 状态）；
//! - 窗口仍保留 `WS_THICKFRAME`，gpui 在无标题栏模式下自己算边框厚度，
//!   所以四边八角的缩放手势和 Alt+Space、Win+方向键这些系统快捷键都还在。
//!
//! 窗口本身用 `TitlebarOptions { appears_transparent: true }` 开成客户区自绘
//! （见 `main.rs`），只保留系统给的无边框窗口语义，不再画系统标题栏。

use gpui_kit::component::{Icon, IconName, Sizable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::NAV_W;
use super::tokens::{Tokens, tokens};
use crate::i18n::t as tr;

/// 标题栏高度。页头自带 12 px 上内边距（原 32 px，减去标题栏吃掉的高度），
/// 两者相加仍是原型里"标题离窗口上沿一段呼吸"的观感，不叠成双倍空白。
pub(crate) const TITLEBAR_H: f32 = 36.;

/// 三个窗口按钮的点击热区宽度；36 高 × 46 宽，比系统 45×30 更好点。
const BUTTON_W: f32 = 46.;

/// 整个标题栏。
pub(crate) fn render_titlebar(window: &Window, cx: &App) -> AnyElement {
    let t = tokens(cx);
    let maximized = window.is_maximized();

    h_flex()
        .id("titlebar")
        .test_support()
        .h(px(TITLEBAR_H))
        .w_full()
        .flex_shrink_0()
        .items_center()
        .bg(t.background)
        .border_b_1()
        .border_color(t.border)
        .text_color(t.foreground)
        // 品牌段吃掉导航的宽度，和左栏对齐；它自己也是拖拽区。
        .child(brand(t))
        // 剩下的整条空白都是拖拽区：双击最大化 / 贴靠分屏交给系统。
        .child(
            div()
                .id("titlebar-drag")
                .flex_1()
                .min_w_0()
                .h_full()
                .window_control_area(WindowControlArea::Drag),
        )
        .child(window_button(
            "win-min",
            tr("最小化"),
            IconName::WindowMinimize,
            WindowControlArea::Min,
            false,
            t,
            |window| window.minimize_window(),
        ))
        .child(window_button(
            "win-max",
            if maximized {
                tr("还原窗口")
            } else {
                tr("最大化")
            },
            if maximized {
                IconName::WindowRestore
            } else {
                IconName::WindowMaximize
            },
            WindowControlArea::Max,
            false,
            t,
            |window| window.zoom_window(),
        ))
        .child(window_button(
            "win-close",
            tr("关闭"),
            IconName::WindowClose,
            WindowControlArea::Close,
            true,
            t,
            |window| window.remove_window(),
        ))
        .into_any_element()
}

/// 品牌：一枚 18 px 的应用标记（同一重取景框的双框几何，对应 ICO 源文件）+ 名字。
fn brand(t: Tokens) -> AnyElement {
    h_flex()
        .id("titlebar-brand")
        .test_support()
        .h_full()
        // 与导航同宽是下限而不是定宽：英文副标题「Duplicate finder」比中文长，
        // 定宽 186 会把它截成「Dupli…」；内容比 186 宽时让品牌段自己撑开，
        // 右边那条拖拽区（flex_1）负责吃掉剩下的宽度。
        .min_w(px(NAV_W))
        .flex_shrink_0()
        .items_center()
        .gap(px(9.))
        .pl(px(14.))
        .pr(px(10.))
        .window_control_area(WindowControlArea::Drag)
        .child(
            // 和 exe 图标同一枚：彩色草书「影」。位图 256 px，交给 GPUI 缩到 20；
            // 之前的"两重错位取景框"是旧标，2026-12-23 换成书法字标后一并撤掉。
            img(crate::brand::icon_path())
                .size(px(20.))
                .rounded(px(4.))
                .flex_shrink_0(),
        )
        .child(
            div()
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(tr("壹影")),
        )
        .child(div().w(px(1.)).h(px(12.)).bg(t.border).flex_shrink_0())
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_size(px(11.5))
                .text_color(t.faint)
                .child(tr("图片去重")),
        )
        .into_any_element()
}

/// 一个窗口按钮：应用自己的线性图标 + 主题语义色。
///
/// 关闭用 danger 底；其余 hover 时抬到 surface（深色更亮、浅色更白），
/// 都是主题里的表面色，不另写 hex。
fn window_button(
    id: &'static str,
    label: SharedString,
    icon: IconName,
    area: WindowControlArea,
    is_close: bool,
    t: Tokens,
    fallback: impl Fn(&mut Window) + 'static,
) -> AnyElement {
    let hover_bg = if is_close { t.danger } else { t.surface };
    let hover_fg = if is_close {
        t.danger_fg
    } else {
        t.foreground
    };
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .test_support()
        .flex()
        .items_center()
        .justify_center()
        .w(px(BUTTON_W))
        .h_full()
        .flex_shrink_0()
        .text_color(t.muted_foreground)
        .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
        .window_control_area(area)
        // Windows 上点按由系统的非客户区流程处理（含贴靠与系统动画）；
        // 其他平台没有这套机制，退回应用侧的点击回调。
        .when(!cfg!(target_os = "windows"), |el| {
            el.on_click(move |_, window, _| fallback(window))
        })
        .child(Icon::new(icon).with_size(px(14.)))
        .into_any_element()
}
