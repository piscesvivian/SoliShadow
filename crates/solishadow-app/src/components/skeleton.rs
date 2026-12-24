//! 占位块：缩略图还没生成时的那块灰。
//!
//! 目前只用在缩略图容器里（`Skeleton::fill()`，撑满父级）。颜色取主题的
//! border，不再让各页面自己挑一格灰。

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::*;

#[derive(gpui_kit::IntoElement, Default)]
pub struct Skeleton;

impl Skeleton {
    /// 撑满父级（缩略图容器里的占位）。
    pub fn fill() -> Self {
        Self
    }
}

impl RenderOnce for Skeleton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        div().w_full().h_full().bg(t.border)
    }
}
