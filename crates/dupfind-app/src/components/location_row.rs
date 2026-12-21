//! 扫描位置行：28 px 介质图标 + 路径 / 元信息 + 右侧槽位（已索引标记、移除按钮）。
//!
//! 原型 `.loc-row`：行内边距 8、圆角 6、悬停提亮；路径 13 px、元信息 12 px。
//! 元信息是富文本（文件数 + 介质 + 速率，按快慢着色），所以由页面拼好传进来；
//! 右侧槽位先后顺序也由页面决定（保护锁 → 状态 → 移除）。

use gpui_kit::component::{h_flex, v_flex, ActiveTheme as _, Icon, IconName, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::*;

#[derive(gpui_kit::IntoElement)]
pub struct LocationRow {
    id: ElementId,
    path_id: ElementId,
    meta_id: ElementId,
    path: SharedString,
    meta: Option<AnyElement>,
    trailing: Vec<AnyElement>,
    protected: bool,
}

impl LocationRow {
    /// `id` 是整行（`root-row-N`），`path_id` / `meta_id` 供几何验收分别量两行。
    pub fn new(
        id: impl Into<ElementId>,
        path_id: impl Into<ElementId>,
        meta_id: impl Into<ElementId>,
        path: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            path_id: path_id.into(),
            meta_id: meta_id.into(),
            path: path.into(),
            meta: None,
            trailing: Vec::new(),
            protected: false,
        }
    }

    /// 保护态：图标框转 `primary-soft`、图标转主色（原型 `.loc-row.protected .loc-ico`）。
    pub fn protected(mut self, on: bool) -> Self {
        self.protected = on;
        self
    }

    /// 路径下方的元信息行（富文本，由页面拼）。
    pub fn meta(mut self, meta: impl IntoElement) -> Self {
        self.meta = Some(meta.into_any_element());
        self
    }

    /// 行右侧的槽位（保护锁 / 已索引标记 / 移除按钮），按调用顺序排。
    pub fn trailing(mut self, el: impl IntoElement) -> Self {
        self.trailing.push(el.into_any_element());
        self
    }
}

impl RenderOnce for LocationRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let soft = crate::palette::primary_soft(t);
        let mut texts = v_flex().flex_1().min_w_0().gap_0().child(
            div()
                .id(self.path_id)
                .test_support()
                .truncate()
                .text_size(px(13.))
                .line_height(relative(1.45))
                .text_color(t.foreground)
                .child(self.path),
        );
        if let Some(meta) = self.meta {
            texts = texts.child(div().id(self.meta_id).test_support().child(meta));
        }
        h_flex()
            .id(self.id)
            .test_support()
            .w_full()
            .min_w_0()
            .gap_3()
            .p_2()
            .rounded(px(6.))
            .hover(|s| s.bg(t.muted))
            .child(
                div()
                    .w(px(28.))
                    .h(px(28.))
                    .flex_shrink_0()
                    .rounded(px(4.))
                    .bg(if self.protected { soft } else { t.muted })
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        Icon::new(IconName::HardDrive)
                            .with_size(px(15.))
                            .text_color(if self.protected {
                                t.primary
                            } else {
                                t.muted_foreground
                            }),
                    ),
            )
            .child(texts)
            .children(self.trailing)
    }
}
