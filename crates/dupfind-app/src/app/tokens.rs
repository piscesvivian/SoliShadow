//! 语义色快照与几个跨块共享的小件（meter / clickable / head_note）。

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::state::AppState;

/// 语义色的**拷贝**快照，全部取自组件库主题（`cx.theme()`）。
///
/// 为什么拷贝而不是每次 `cx.theme()`：
/// 它借的是 `&mut Context`，留成局部变量后所有 `cx.listener(...)` 都撞借用检查。
/// 为什么不再自己写 hex：浅色/深色、圆角、字体缩放都归组件的 Theme 管，
/// 应用侧再存一套色板就等于把两套主题系统并起来，永远对不齐。
#[derive(Clone, Copy)]
#[allow(dead_code)] // 调色板按原型整体搬运，个别颜色留给后续区块
pub(crate) struct Tokens {
    /// --bg 页面底色
    pub(crate) background: Hsla,
    /// --surface 卡片
    pub(crate) surface: Hsla,
    /// --surface-2 次级块 / hover
    pub(crate) muted: Hsla,
    /// --fg
    pub(crate) foreground: Hsla,
    /// --muted
    pub(crate) muted_foreground: Hsla,
    /// --border
    pub(crate) border: Hsla,
    /// --border-strong
    pub(crate) border_strong: Hsla,
    /// --primary
    pub(crate) primary: Hsla,
    /// --primary-fg
    pub(crate) primary_fg: Hsla,
    /// --primary-soft（主色 14% / 10% 透明底：保护区锁、保护中徽标）
    pub(crate) primary_soft: Hsla,
    /// --danger
    pub(crate) danger: Hsla,
    /// --success
    pub(crate) success: Hsla,
    /// --warn
    pub(crate) warn: Hsla,
    /// --sel 选中行
    pub(crate) sel: Hsla,
    /// --elevated 浮起一层的块（底部汇总条）
    pub(crate) elevated: Hsla,
}

/// 一次性把主题语义 token 摊成值快照。浅色/深色由 `ThemeMode` 决定，
/// 应用侧不判断模式、也不持有第二套色板。
pub(crate) fn tokens(cx: &App) -> Tokens {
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
        primary_soft: crate::palette::primary_soft(th),
        danger: th.danger,
        success: th.success,
        warn: th.warning,
        sel: th.selection,
        elevated: th.popover,
    }
}

/// 给组件套一层可被 driver 找到的壳。
///
/// `test_support()` 在没开 `driver` feature 时是空操作（原样返回），开了之后
/// 这层会把自己注册进观测表；组件（Button / SidebarMenuItem …）自己不注册，
/// 所以验收要点哪个组件，就把它包在这里并给一个稳定 id。
/// 验收用的“可选中包裹层”：给 driver 一个稳定的 id 来读几何，不影响布局。
pub(crate) fn meter(id: impl Into<ElementId>, el: impl IntoElement) -> AnyElement {
    div()
        .id(id)
        .test_support()
        .w_full()
        .child(el)
        .into_any_element()
}

pub(crate) fn clickable(id: impl Into<ElementId>, el: impl IntoElement) -> AnyElement {
    div().id(id).test_support().child(el).into_any_element()
}

/// 卡头右侧的说明字（原型 fs-sm muted）。
pub(crate) fn head_note(cx: &mut Context<AppState>, text: impl Into<SharedString>) -> AnyElement {
    let t = tokens(cx);
    div()
        .flex_shrink_0()
        .text_xs()
        .text_color(t.muted_foreground)
        .child(text.into())
        .into_any_element()
}
