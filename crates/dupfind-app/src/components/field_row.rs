//! 设置行：左侧标题（+ 可选副标题），右侧控件。
//!
//! 两种形态在原型里是同一类东西：
//! - `switch`：13 px 标题 + 12 px 副标题，上下各 8 px（扫描设置的开关行）；
//! - `label`：12 px 定宽标签 + 控件（设置页的外观 / 语言）。
//! 行 id 由页面给，`-t` / `-s` 两个测量 id 由组件派生，driver 用例不用改。

use gpui_kit::component::{h_flex, v_flex, ActiveTheme as _};
use gpui_kit::prelude::*;
use gpui_kit::*;

#[derive(gpui_kit::IntoElement)]
pub struct FieldRow {
    id: Option<&'static str>,
    title: SharedString,
    sub: Option<SharedString>,
    label_width: Option<f32>,
    control: Option<AnyElement>,
}

impl FieldRow {
    /// 开关行：标题 + 副标题 + 右侧开关。
    pub fn switch(id: &'static str, title: impl Into<SharedString>) -> Self {
        Self {
            id: Some(id),
            title: title.into(),
            sub: None,
            label_width: None,
            control: None,
        }
    }

    /// 标签行：定宽小标签 + 右侧控件（56 px 是原型 `pref-label` 的宽度）。
    pub fn label(id: &'static str, title: impl Into<SharedString>) -> Self {
        Self {
            id: Some(id),
            title: title.into(),
            sub: None,
            label_width: Some(56.),
            control: None,
        }
    }

    pub fn sub(mut self, sub: impl Into<SharedString>) -> Self {
        self.sub = Some(sub.into());
        self
    }

    pub fn control(mut self, control: impl IntoElement) -> Self {
        self.control = Some(control.into_any_element());
        self
    }
}

impl RenderOnce for FieldRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let control = self.control;
        if let Some(label_width) = self.label_width {
            let id = self.id.unwrap_or("field");
            return h_flex()
                .id(id)
                .test_support()
                .w_full()
                .gap_4()
                .items_center()
                .child(
                    div()
                        .id(format!("{id}-l"))
                        .test_support()
                        .w(px(label_width))
                        .flex_shrink_0()
                        .text_size(px(12.))
                        .line_height(relative(1.45))
                        .text_color(t.muted_foreground)
                        .child(self.title),
                )
                .children(control)
                .into_any_element();
        }
        let mut texts = v_flex().flex_1().min_w_0().gap_0().child(
            div()
                .id(format!("{}-t", self.id.unwrap_or("field")))
                .test_support()
                .text_size(px(13.))
                .line_height(relative(1.45))
                .text_color(t.foreground)
                .child(self.title),
        );
        if let Some(sub) = self.sub {
            texts = texts.child(
                div()
                    .id(format!("{}-s", self.id.unwrap_or("field")))
                    .test_support()
                    .text_size(px(12.))
                    .line_height(relative(1.45))
                    .text_color(t.muted_foreground)
                    .child(sub),
            );
        }
        match self.id {
            Some(id) => h_flex()
                .id(id)
                .test_support()
                .w_full()
                .items_center()
                .gap_3()
                .py_2()
                .child(texts)
                .children(control)
                .into_any_element(),
            None => h_flex()
                .w_full()
                .items_center()
                .gap_3()
                .py_2()
                .child(texts)
                .children(control)
                .into_any_element(),
        }
    }
}
