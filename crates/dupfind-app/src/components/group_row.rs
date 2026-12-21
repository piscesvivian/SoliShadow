//! 分组行：左侧列表的 56px 媒体行——缩略图、组名、副行、可选右侧体积。
//!
//! 结果页与相似图页原先各拼一遍同样的 h_flex；这里只把结构收口，
//! 缩略图仍由页面传进来（缩略图缓存与 `ensure_thumb` 在页面状态里）。
//!
//! 缺口说明：组件库 `ListItem` 的选中态用 `list_active`/`accent`，且没有
//! `on_mouse_up` 回调，套上去会改变现有的"muted 底 + primary 描边"与右键
//! 抬起行为；因此这一行保留自建，只复用 `h_flex` 与主题 token。

use std::rc::Rc;

use gpui_kit::component::{h_flex, v_flex, ActiveTheme as _};
use gpui_kit::prelude::*;
use gpui_kit::*;

#[derive(gpui_kit::IntoElement)]
pub struct GroupRow {
    id: ElementId,
    label: SharedString,
    thumb: Option<AnyElement>,
    title: SharedString,
    title_size: f32,
    meta: SharedString,
    tag: Option<AnyElement>,
    trailing: Option<AnyElement>,
    selected: bool,
    on_click: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>>,
    on_right_click: Option<Rc<dyn Fn(&MouseUpEvent, &mut Window, &mut App)>>,
}

impl GroupRow {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            thumb: None,
            title: SharedString::default(),
            title_size: 13.,
            meta: SharedString::default(),
            tag: None,
            trailing: None,
            selected: false,
            on_click: None,
            on_right_click: None,
        }
    }

    pub fn thumb(mut self, el: impl IntoElement) -> Self {
        self.thumb = Some(el.into_any_element());
        self
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn title_size(mut self, size: f32) -> Self {
        self.title_size = size;
        self
    }

    pub fn meta(mut self, meta: impl Into<SharedString>) -> Self {
        self.meta = meta.into();
        self
    }

    /// 副行后面的小标签（结果页的"候选"）。
    pub fn tag(mut self, el: impl IntoElement) -> Self {
        self.tag = Some(el.into_any_element());
        self
    }

    /// 右对齐的体积（相似图页）。
    pub fn trailing(mut self, el: impl IntoElement) -> Self {
        self.trailing = Some(el.into_any_element());
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    pub fn on_right_click(
        mut self,
        handler: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_right_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for GroupRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let selected = self.selected;
        let mut row = h_flex()
            .id(self.id)
            .test_support()
            .aria_label(self.label)
            .w_full()
            .h(px(56.))
            .min_h_0()
            .items_center()
            .overflow_hidden()
            // 原型 `.grow`：padding 6 px、间距 12 px（不是 12/8，差 2 px 就会在叠图里出重影）。
            .px(px(6.))
            .gap_3()
            .bg(if selected { t.muted } else { t.background })
            .border_b_1()
            .border_color(t.border)
            .when(selected, |el| el.border_1().border_color(t.primary))
            .hover(|s| s.bg(t.muted));

        if let Some(on_click) = self.on_click {
            row = row.on_click(move |e, window, cx| on_click(e, window, cx));
        }
        if let Some(on_right_click) = self.on_right_click {
            row = row.on_mouse_up(MouseButton::Right, move |e, window, cx| {
                on_right_click(e, window, cx)
            });
        }
        if let Some(thumb) = self.thumb {
            row = row.child(thumb);
        }
        row = row.child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_0p5()
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(self.title_size))
                        .child(self.title),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_xs()
                        .text_color(t.muted_foreground)
                        .child(self.meta),
                ),
        );
        if let Some(tag) = self.tag {
            row = row.child(tag);
        }
        if let Some(trailing) = self.trailing {
            row = row.child(trailing);
        }
        row
    }
}
