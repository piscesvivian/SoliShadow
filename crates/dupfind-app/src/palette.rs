//! 组件库色板对齐设计原型（`design/prototype.html` 的 token 表）。
//!
//! 为什么改全局色板而不是每页各调一遍：
//! 原型里的 `--bg / --surface / --border / --fg / --primary` 是一套语义色，
//! 页面只引用语义名。实现侧同样只引用 `cx.theme()` 的语义字段，所以把这张表
//! 装进主题就够了；页面代码里不该再出现第二套 hex。
//!
//! 切换深浅时 `Theme` 会重新加载该模式的默认主题（把颜色盖回去），
//! 因此调用方必须在**设置 mode 之后**再调一次本函数，见 `AppState::apply_theme_mode`。

use gpui_kit::component::Theme;

/// 原型 `--primary-soft`：深色 14%、浅色 10% 的主色透明底。
///
/// 组件库主题里没有这一档（只有 selection / accent），保护区锁与「保护中」徽标要用它，
/// 所以在色板这边按同一个口径算，页面里不再出现第二组透明度数字。
pub(crate) fn primary_soft(theme: &Theme) -> gpui_kit::Hsla {
    theme
        .primary
        .opacity(if theme.mode.is_dark() { 0.14 } else { 0.10 })
}

/// 按深浅两套把主题字段改成原型的值。
pub(crate) fn apply(theme: &mut Theme, dark: bool) {
    let c = |hex: u32| gpui_kit::rgb(hex).into();
    if dark {
        // 原型 [data-theme="dark"]
        theme.background = c(0x0c0d0f);
        theme.group_box = c(0x131519);
        theme.muted = c(0x1b1f24);
        theme.foreground = c(0xe9ebee);
        theme.muted_foreground = c(0x8d939c);
        theme.border = c(0x23272d);
        theme.sidebar = c(0x131519);
        theme.sidebar_accent = c(0x1b1f24);
        theme.sidebar_accent_foreground = c(0xe9ebee);
        theme.primary = c(0x6f9dff);
        theme.primary_hover = c(0x83acff);
        theme.primary_active = c(0x5c8af0);
        theme.primary_foreground = c(0x08101f);
        theme.selection = c(0x6f9dff).opacity(0.10);
        theme.danger = c(0xe9685f);
        theme.success = c(0x4fbf8b);
        theme.warning = c(0xd8a950);
    } else {
        // 原型 [data-theme="light"]
        theme.background = c(0xf6f7f9);
        theme.group_box = c(0xffffff);
        theme.muted = c(0xf0f2f5);
        theme.foreground = c(0x191c21);
        theme.muted_foreground = c(0x5d6470);
        theme.border = c(0xe3e6ea);
        theme.sidebar = c(0xffffff);
        theme.sidebar_accent = c(0xf0f2f5);
        theme.sidebar_accent_foreground = c(0x191c21);
        theme.primary = c(0x2f6feb);
        theme.primary_hover = c(0x255ecb);
        theme.primary_active = c(0x1f54b5);
        theme.primary_foreground = c(0xffffff);
        theme.selection = c(0x2f6feb).opacity(0.07);
        theme.danger = c(0xd1413a);
        theme.success = c(0x1f8f5f);
        theme.warning = c(0x9a6b12);
    }
}
