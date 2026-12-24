//! 文件卡：200px 宽、104px 缩略图、文件名 / 路径 / 底部操作区。
//!
//! 结果页与相似图页的卡片只差"是否可点选高亮"，这里用一个 `children` 列表收口；
//! 缩略图仍由页面构建（图片缓存属于页面状态）。
//!
//! 缺口说明：组件库没有"文件卡"这种复合语义（缩略图 + 角标 + 操作区），因此自建，
//! 并复用 `StatusTag` / `Button` 做角标与操作按钮。

use std::rc::Rc;

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

/// 文件卡的判定态，对应原型 `.tile.mark-keep` / `.tile.mark-del`。
///
/// 删除态不只是换个角标：整卡底色转危险色、描边加深、缩略图压暗；
/// 保留态只描一圈成功色。两者一眼可分，又不会把图片本身盖住。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FileMark {
    None,
    Keep,
    Delete,
}

#[derive(gpui_kit::IntoElement)]
pub struct FileCard {
    id: ElementId,
    label: SharedString,
    visual: Option<AnyElement>,
    corner: Option<AnyElement>,
    name: SharedString,
    sub: Option<SharedString>,
    tip: Option<SharedString>,
    width: f32,
    thumb_ratio: Option<f32>,
    focused: bool,
    mark: FileMark,
    children: Vec<AnyElement>,
    on_click: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>>,
    on_right_click: Option<Rc<dyn Fn(&MouseUpEvent, &mut Window, &mut App)>>,
}

impl FileCard {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            visual: None,
            corner: None,
            name: SharedString::default(),
            sub: None,
            tip: None,
            width: 200.,
            thumb_ratio: None,
            focused: false,
            mark: FileMark::None,
            children: Vec::new(),
            on_click: None,
            on_right_click: None,
        }
    }
    /// 104px 高的缩略图容器（图片或扩展名占位）。
    pub fn visual(mut self, el: impl IntoElement) -> Self {
        self.visual = Some(el.into_any_element());
        self
    }
    /// 缩略图左上角的保留 / 删除角标。
    pub fn corner(mut self, el: impl IntoElement) -> Self {
        self.corner = Some(el.into_any_element());
        self
    }
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = name.into();
        self
    }
    /// 次行（所属目录）。
    pub fn sub(mut self, sub: impl Into<SharedString>) -> Self {
        self.sub = Some(sub.into());
        self
    }
    /// 悬停提示的正文：给完整路径，不是卡里被省略的那一截。
    pub fn tip(mut self, tip: impl Into<SharedString>) -> Self {
        self.tip = Some(tip.into());
        self
    }
    /// 卡宽：结果页按原型 `.tiles` 的 auto-fill 栅格算出来（相似图页固定 200）。
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
    /// 缩略图按宽高比撑开（原型 `.thumb` 是 4/3）；不设就用固定 104 px。
    pub fn thumb_ratio(mut self, ratio: f32) -> Self {
        self.thumb_ratio = Some(ratio);
        self
    }
    /// 选中态：muted 底 + primary 描边（结果页的当前卡片）。
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }
    /// 判定态：保留 = 成功色描边；删除 = 危险色描边 + 缩略图压暗（卡片仍是白底）。
    pub fn mark(mut self, mark: FileMark) -> Self {
        self.mark = mark;
        self
    }
    pub fn child(mut self, el: impl IntoElement) -> Self {
        self.children.push(el.into_any_element());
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

impl RenderOnce for FileCard {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let focused = self.focused;
        let mark = self.mark;
        // 名字/路径在卡里会被省略；悬停整卡时给完整路径（调用点传 `tip`）。
        let mut tip = match self.tip.clone() {
            Some(tip) => tip.to_string(),
            None => {
                let mut s = self.name.to_string();
                if let Some(sub) = &self.sub {
                    s.push('\n');
                    s.push_str(sub);
                }
                s
            }
        };
        if tip.is_empty() {
            tip = self.name.to_string();
        }
        // 原型 `.tile` / `.tile.mark-keep` / `.tile.mark-del`：底色与描边都按判定态走，
        // 删除态是 `color-mix(--danger 7%, --surface)` 的浅红底，不是纯白。
        let (bg, border) = match mark {
            FileMark::Delete => (
                crate::palette::mix(t.group_box, t.danger, 0.07),
                crate::palette::mix(t.border, t.danger, 0.40),
            ),
            FileMark::Keep => (t.group_box, crate::palette::mix(t.border, t.success, 0.42)),
            FileMark::None => (t.group_box, t.border),
        };
        // 原型 `.tile` 自身没有内边距：缩略图通栏贴边，只有 `.tile-body` 有 8 px 内边距。
        // 之前把 8 px 加在卡片上，缩略图被挤窄 16 px，整张卡也就矮了 3 px。
        let mut card = v_flex()
            .id(self.id)
            .test_support()
            .aria_label(self.label)
            .w(px(self.width))
            .flex_shrink_0()
            .rounded(px(crate::app::design::control::TILE_RADIUS))
            .overflow_hidden()
            .bg(bg)
            .border_1()
            .border_color(border)
            // 原型 `.tile:hover` 只把描边加深一档，不用主色（主色留给「当前预览」）。
            .hover(|s| s.border_color(crate::palette::border_strong(t)))
            .tooltip(move |window, cx| {
                Tooltip::new(SharedString::from(tip.clone())).build(window, cx)
            });
        // 原型 `.tile.focused`：`border-color:--primary` + `box-shadow:0 0 0 1px --primary`
        // —— 1 px 描边 + 圈外再 1 px 主色环，整卡是圆的（圆角跟着 `.tile` 的 r-md）。
        // 用外扩 1 px、无模糊的阴影而不是加宽描边：描边会吃掉内容 1 px，卡高就变了。
        if focused {
            card = card.shadow(vec![gpui_kit::BoxShadow::new(
                px(0.),
                px(0.),
                t.primary,
            )
            .spread_radius(px(1.))]);
        }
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
                // 原型 `.thumb` 的背景是 checkered 底色（浅色下≈ surface-2），
                // 缩略图还没生成时这一层就是占位块。
                .bg(t.muted)
                .flex()
                .items_center()
                .justify_center();
            stage = match self.thumb_ratio {
                Some(ratio) => stage.aspect_ratio(ratio),
                None => stage.h(px(104.)),
            };
            // 蒙版只作用在缩略图本身，由调用点把它加在 `img` / 占位层上。
            // 加在 stage 上会把角标、序号一起压暗，还会因图片走缓存/占位出现两态不一致。
            // 角标必须排在缩略图**之后**：GPUI 按子元素顺序绘制，先加角标会被不透明的
            // 图片整块盖住（删除态因为图只有 0.45 不透明，才勉强透出来）。
            if self.corner.is_some() {
                stage = stage.relative();
            }
            stage = stage.child(visual);
            if let Some(corner) = self.corner {
                stage = stage.child(div().absolute().top(px(6.)).left(px(6.)).child(corner));
            }
            card = card.child(stage);
        }
        // `.tile-body`：8 px 内边距、3 px 间距，名字 12/17.4、路径 11/15.95。
        let mut body = v_flex().w_full().min_w_0().p_2().gap(px(3.)).child(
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
                    // 原型 `.tile-path` 是 `direction:rtl` + 省略号在开头：目录的末尾比盘符有用。
                    // 这里不预先截字符串（调用点给完整目录），只把省略号挪到左边。
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis_start()
                    .text_size(px(11.))
                    .line_height(px(15.95))
                    // 原型 `.tile-path` 用 --faint。
                    .text_color(crate::palette::faint(t))
                    .child(sub),
            );
        }
        if !self.children.is_empty() {
            // `.tile-sub`：原型是 `margin-top:2px` + 20 px 高的按钮。按钮按用户要求
            // 拔到 22 px，那 2 px 就由行内 gap 吃掉，否则整张卡会高出原型 2 px。
            body = body.child(v_flex().w_full().min_w_0().children(self.children));
        }
        card.child(body)
    }
}
