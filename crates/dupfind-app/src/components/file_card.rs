//! 文件卡：200px 宽、104px 缩略图、文件名 / 路径 / 底部操作区。
//!
//! 结果页与相似图页的卡片只差"是否可点选高亮"，这里用一个 `children` 列表收口；
//! 缩略图仍由页面构建（图片缓存属于页面状态）。
//!
//! 缺口说明：组件库没有"文件卡"这种复合语义（缩略图 + 角标 + 操作区），因此自建，
//! 并复用 `StatusTag` / `Button` 做角标与操作按钮。

use std::rc::Rc;

use gpui_kit::component::{v_flex, ActiveTheme as _};
use gpui_kit::prelude::*;
use gpui_kit::*;

#[derive(gpui_kit::IntoElement)]
pub struct FileCard {
    id: ElementId,
    label: SharedString,
    visual: Option<AnyElement>,
    corner: Option<AnyElement>,
    name: SharedString,
    sub: Option<SharedString>,
    width: f32,
    thumb_ratio: Option<f32>,
    focused: bool,
    children: Vec<AnyElement>,
    on_click: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>>,
    on_right_click: Option<Rc<dyn Fn(&MouseUpEvent, &mut Window, &mut App)>>,
}

impl FileCard {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(), label: label.into(), visual: None, corner: None,
            name: SharedString::default(), sub: None, width: 200., thumb_ratio: None,
            focused: false, children: Vec::new(), on_click: None, on_right_click: None,
        }
    }
    /// 104px 高的缩略图容器（图片或扩展名占位）。
    pub fn visual(mut self, el: impl IntoElement) -> Self {
        self.visual = Some(el.into_any_element()); self
    }
    /// 缩略图左上角的保留 / 删除角标。
    pub fn corner(mut self, el: impl IntoElement) -> Self {
        self.corner = Some(el.into_any_element()); self
    }
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = name.into(); self
    }
    /// 次行（所属目录）。
    pub fn sub(mut self, sub: impl Into<SharedString>) -> Self {
        self.sub = Some(sub.into()); self
    }
    /// 卡宽：结果页按原型 `.tiles` 的 auto-fill 栅格算出来（相似图页固定 200）。
    pub fn width(mut self, width: f32) -> Self {
        self.width = width; self
    }
    /// 缩略图按宽高比撑开（原型 `.thumb` 是 4/3）；不设就用固定 104 px。
    pub fn thumb_ratio(mut self, ratio: f32) -> Self {
        self.thumb_ratio = Some(ratio); self
    }
    /// 选中态：muted 底 + primary 描边（结果页的当前卡片）。
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused; self
    }
    pub fn child(mut self, el: impl IntoElement) -> Self {
        self.children.push(el.into_any_element()); self
    }
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler)); self
    }
    pub fn on_right_click(
        mut self,
        handler: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_right_click = Some(Rc::new(handler)); self
    }
}

impl RenderOnce for FileCard {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let focused = self.focused;
        // 原型 `.tile` 自身没有内边距：缩略图通栏贴边，只有 `.tile-body` 有 8 px 内边距。
        // 之前把 8 px 加在卡片上，缩略图被挤窄 16 px，整张卡也就矮了 3 px。
        let mut card = v_flex()
            .id(self.id)
            .test_support()
            .aria_label(self.label)
            .w(px(self.width))
            .flex_shrink_0()
            .rounded(px(6.))
            .overflow_hidden()
            .bg(if focused { t.muted } else { t.background })
            .border_1()
            .border_color(if focused { t.primary } else { t.border })
            .hover(|s| s.border_color(t.primary));
        if let Some(on_click) = self.on_click {
            card = card.on_click(move |e, window, cx| on_click(e, window, cx));
        }
        if let Some(on_right_click) = self.on_right_click {
            card = card.on_mouse_up(MouseButton::Right, move |e, window, cx| {
                on_right_click(e, window, cx)
            });
        }
        if let Some(visual) = self.visual {
            let mut stage = div()
                .w_full()
                .overflow_hidden()
                .bg(t.border)
                .flex()
                .items_center()
                .justify_center();
            stage = match self.thumb_ratio {
                Some(ratio) => stage.aspect_ratio(ratio),
                None => stage.h(px(104.)),
            };
            if let Some(corner) = self.corner {
                stage = stage
                    .relative()
                    .child(div().absolute().top(px(6.)).left(px(6.)).child(corner));
            }
            card = card.child(stage.child(visual));
        }
        // `.tile-body`：8 px 内边距、3 px 间距，名字 12/17.4、路径 11/15.95。
        let mut body = v_flex()
            .w_full()
            .min_w_0()
            .p_2()
            .gap(px(3.))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.))
                    .line_height(px(17.4))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.name),
            );
        if let Some(sub) = self.sub {
            body = body.child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(11.))
                    .line_height(px(15.95))
                    .text_color(t.muted_foreground)
                    .child(sub),
            );
        }
        if !self.children.is_empty() {
            // `.tile-sub` 比上一行再低 2 px（原型 margin-top:2px）。
            body = body.child(v_flex().w_full().min_w_0().mt(px(2.)).children(self.children));
        }
        card.child(body)
    }
}
