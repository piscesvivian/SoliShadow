//! 分组行：左侧列表的 56px 媒体行——缩略图、组名、副行、可选右侧体积。
//!
//! 结果页与相似图页原先各拼一遍同样的 h_flex；这里只把结构收口，
//! 缩略图仍由页面传进来（缩略图缓存与 `ensure_thumb` 在页面状态里）。
//!
//! 缺口说明：组件库 `ListItem` 的选中态用 `list_active`/`accent`，且没有
//! `on_mouse_up` 回调，套上去会改变现有的"muted 底 + primary 描边"与右键
//! 抬起行为；因此这一行保留自建，只复用 `h_flex` 与主题 token。

use std::rc::Rc;

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::design::{control, fs};

#[derive(gpui_kit::IntoElement)]
pub struct GroupRow {
    id: ElementId,
    label: SharedString,
    thumb: Option<AnyElement>,
    title: SharedString,
    title_size: f32,
    meta: SharedString,
    tip: Option<SharedString>,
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
            title_size: control::GROUP_NAME_FS,
            meta: SharedString::default(),
            tip: None,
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

    /// 悬停提示：行里的组名/路径都会被省略，悬停给出这一组的完整路径。
    pub fn tip(mut self, tip: impl Into<SharedString>) -> Self {
        self.tip = Some(tip.into());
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
        let tip = self
            .tip
            .clone()
            .unwrap_or_else(|| SharedString::from(self.title.to_string()));
        let mut row = h_flex()
            .id(self.id)
            .test_support()
            .aria_label(self.label)
            .w_full()
            .h(px(control::GROUP_ROW_H))
            .min_h_0()
            .items_center()
            .overflow_hidden()
            // 原型 `.grow`：padding 6 px、间距 12 px（不是 12/8，差 2 px 就会在叠图里出孤影）。
            .px(px(6.))
            .gap_3()
            .rounded(px(control::GROUP_RADIUS))
            // 左栏是白底；行间没有分隔线（原型 `.grow` 只有圆角 hover/选中底）。
            .bg(if selected { t.selection } else { t.group_box })
            .hover(|s| s.bg(t.muted))
            .tooltip(move |window, cx| {
                Tooltip::new(SharedString::from(tip.clone())).build(window, cx)
            });
        // 原型 `.grow.active`：`box-shadow: inset 0 0 0 1px color-mix(--primary 35%)`。
        // 用内阴影而不是描边：描边会占掉内容 1 px，56 px 的行高就对不上了。
        if selected {
            row = row.shadow(vec![gpui_kit::BoxShadow::new(
                px(0.),
                px(0.),
                t.primary.opacity(0.35),
            )
            .spread_radius(px(1.))
            .inset()]);
        }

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
                .gap(px(2.))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(self.title_size))
                        // 原型 `.gname` 行高 1.25、`.gmeta` 行高 1.45：不写死会被
                        // 组件默认行高（≈1.7em）撑开，两行之间就"松"了。
                        .line_height(px(self.title_size * 1.25))
                        // 原型 `.grow.active .gname{color:var(--fg-strong); font-weight:600}`。
                        .when(selected, |el| {
                            el.text_color(t.foreground)
                                .font_weight(FontWeight::SEMIBOLD)
                        })
                        .child(self.title),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(fs::XS))
                        .line_height(px(fs::XS * 1.45))
                        // 原型 `.gmeta` 用 --faint（比 muted 再淡一档）。
                        .text_color(crate::palette::faint(t))
                        .child(self.meta),
                ),
        );
        if let Some(trailing) = self.trailing {
            row = row.child(trailing);
        }
        row
    }
}
