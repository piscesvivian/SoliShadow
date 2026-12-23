//! 右键菜单（§4 D5）：在资源管理器中显示 / 复制路径 / 保护此文件夹。
//!
//! 位置用窗口坐标 + 根层绝对定位：三栏自己会滚动，菜单挂在滚动容器里会跟着跑。

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::tokens::tokens;
use crate::i18n::t as tr;
use crate::state::AppState;

impl AppState {
    pub(super) fn render_ctx_menu(
        &mut self,
        x: f32,
        y: f32,
        path: std::path::PathBuf,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = tokens(cx);
        let protected = self.is_protected(&path);
        let show_path = path.clone();
        let copy_path = path.clone();
        let protect = path.clone();
        let panel = v_flex()
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(220.))
            .p_1()
            .rounded(px(8.))
            .bg(t.surface)
            .border_1()
            .border_color(t.border_strong)
            .shadow_lg()
            .child(
                ctx_row(cx, "ctx-reveal", "在资源管理器中显示").on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.ctx_menu = None;
                        this.reveal(&show_path, cx);
                    }),
                ),
            )
            .child(
                ctx_row(cx, "ctx-copy-path", "复制文件路径").on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(
                            copy_path.to_string_lossy().to_string(),
                        ));
                        this.ctx_menu = None;
                        this.last_action = Some(tr("已复制路径").to_string());
                        cx.notify();
                    }),
                ),
            )
            .child(
                ctx_row(
                    cx,
                    "ctx-protect",
                    if protected {
                        "取消保护此文件夹"
                    } else {
                        "保护此文件夹"
                    },
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.ctx_menu = None;
                        if let Some(d) = protect.parent().map(|p| p.to_path_buf()) {
                            this.protect_dir(d, cx);
                        }
                        cx.notify();
                    }),
                ),
            );

        div()
            .id("ctx-menu-catcher")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.close_ctx_menu(cx)),
            )
            .child(panel)
            .into_any_element()
    }
}

fn ctx_row(
    cx: &mut Context<AppState>,
    id: &'static str,
    label: &'static str,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let t = tokens(cx);
    h_flex()
        .id(id)
        .aria_label(tr(label))
        .w_full()
        .px_2()
        .py_1p5()
        .rounded(px(4.))
        .text_sm()
        .hover(|s| s.bg(t.muted))
        .child(tr(label))
}
