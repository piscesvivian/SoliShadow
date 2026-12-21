//! 全站卡片：1px 描边 + 10px 圆角，可选卡头（标题 + 右侧附件）。
//!
//! 内部复用组件库的 `GroupBox` 收集子项，尺寸/间距照搬原先各页内联写法：
//! 卡头 16/12 带下分隔线，卡身 16/12、子项间距 16、字号 13。

use gpui_kit::component::group_box::{GroupBox, GroupBoxVariants as _};
use gpui_kit::component::{h_flex, ActiveTheme as _};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::i18n::t as tr;

#[derive(gpui_kit::IntoElement)]
pub struct Card {
    id: Option<&'static str>,
    title: Option<&'static str>,
    right: Option<AnyElement>,
    children: Vec<AnyElement>,
    /// 卡身内边距（上右下左）；`None` 用默认 12/16。
    body_pad: Option<(f32, f32, f32, f32)>,
}

impl Card {
    /// 带标题的卡片；标题同时是卡头的 driver id（中文原文，保持原样）。
    pub fn new(title: &'static str) -> Self {
        Self {
            id: None,
            title: Some(title),
            right: None,
            children: Vec::new(),
            body_pad: None,
        }
    }

    /// 卡头单独给一个稳定 id（验收脚本按 id 读卡头高度）。
    pub fn with_id(id: &'static str, title: &'static str) -> Self {
        Self {
            id: Some(id),
            ..Self::new(title)
        }
    }

    /// 无标题卡片（原型里「开始扫描」就是这种：只有描边与内边距）。
    pub fn plain() -> Self {
        Self {
            id: None,
            title: None,
            right: None,
            children: Vec::new(),
            body_pad: None,
        }
    }

    /// 覆盖卡身内边距：进度页的「阶段 / 读取吞吐 / 事件」是上 4、下 8，
    /// 「文件流水」干脆没有卡身（上 0、左右 12、下 12）。
    pub fn body_pad(mut self, top: f32, right: f32, bottom: f32, left: f32) -> Self {
        self.body_pad = Some((top, right, bottom, left));
        self
    }

    /// 卡头右侧的附加内容（说明字、徽标、按钮）。
    pub fn right(mut self, el: impl IntoElement) -> Self {
        self.right = Some(el.into_any_element());
        self
    }

    pub fn child(mut self, el: impl IntoElement) -> Self {
        self.children.push(el.into_any_element());
        self
    }
}

impl RenderOnce for Card {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let (pt, pr, pb, pl) = self.body_pad.unwrap_or((12., 16., 12., 16.));
        let body = StyleRefinement::default()
            .pt(px(pt))
            .pr(px(pr))
            .pb(px(pb))
            .pl(px(pl))
            .gap_4()
            .text_size(px(13.));
        let Card {
            id,
            title,
            right,
            children,
            ..
        } = self;

        let Some(title) = title else {
            return GroupBox::new()
                .fill()
                .bg(t.group_box)
                .border_1()
                .border_color(t.border)
                .rounded(px(10.))
                .gap_0()
                .content_style(body)
                .children(children)
                .into_any_element();
        };

        let mut head = h_flex()
            .id(id.unwrap_or(title))
            .test_support()
            .w_full()
            .min_w_0()
            .items_center()
            .justify_between()
            .gap_3()
            .px_4()
            .py_3()
            .border_b_1()
            .border_color(t.border)
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(13.))
                    .line_height(relative(1.45))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.foreground)
                    .child(tr(title)),
            );
        if let Some(right) = right {
            head = head.child(right);
        }

        GroupBox::new()
            .id(tr(title))
            .title(head)
            .fill()
            .bg(t.group_box)
            .border_1()
            .border_color(t.border)
            .rounded(px(10.))
            .gap_0()
            .content_style(body)
            .children(children)
            .into_any_element()
    }
}
