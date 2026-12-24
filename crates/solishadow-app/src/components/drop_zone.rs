//! 拖放区：虚线框 + 文件夹图标 + 主副文案，整块可点。
//!
//! 原型 `.dropzone`：26 px 图标、13 px 主文案、12 px 副文案、12 px 内边距、
//! 6 px 圆角、悬停转主色边框。点击行为由页面给（系统文件夹选择器）。

use std::rc::Rc;

use gpui_kit::component::{h_flex, v_flex, ActiveTheme as _, Icon, IconName, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::*;

#[derive(gpui_kit::IntoElement)]
pub struct DropZone {
    id: &'static str,
    title_id: &'static str,
    sub_id: &'static str,
    title: SharedString,
    sub: SharedString,
    icon: IconName,
    on_click: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>>,
}

impl DropZone {
    pub fn new(
        id: &'static str,
        title: impl Into<SharedString>,
        sub: impl Into<SharedString>,
    ) -> Self {
        Self {
            id,
            title_id: "dz-title",
            sub_id: "dz-sub",
            title: title.into(),
            sub: sub.into(),
            icon: IconName::FolderClosed,
            on_click: None,
        }
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for DropZone {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let mut zone = h_flex()
            .id(self.id)
            .test_support()
            .w_full()
            .gap_3()
            .p_4()
            .rounded(px(6.))
            .border_1()
            .border_dashed()
            .border_color(t.border)
            .bg(t.muted)
            .hover(|s| s.border_color(t.primary));
        if let Some(on_click) = self.on_click {
            zone = zone.on_click(move |e, window, cx| on_click(e, window, cx));
        }
        zone.child(
            Icon::new(self.icon)
                .with_size(px(26.))
                .text_color(t.primary),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_0p5()
                .child(
                    div()
                        .id(self.title_id)
                        .test_support()
                        .text_size(px(13.))
                        .line_height(relative(1.45))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.foreground)
                        .child(self.title),
                )
                .child(
                    div()
                        .id(self.sub_id)
                        .test_support()
                        .text_xs()
                        .line_height(relative(1.45))
                        .text_color(t.muted_foreground)
                        .child(self.sub),
                ),
        )
    }
}
