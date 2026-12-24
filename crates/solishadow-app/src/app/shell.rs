//! 根布局：整窗底色 + 左侧导航 + 页面；右键菜单与执行前确认盖在最上面。

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::titlebar::{TITLEBAR_H, render_titlebar};
use super::tokens::tokens;
use crate::state::AppState;

impl Render for AppState {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        // 两个坑叠在一起：
        // ① `Window::bounds()` 是**物理像素**，`px()` 是 DIP，200% 缩放下不除 scale 会把 1780 当 1780 DIP；
        // ② `bounds()` 是含标题栏的外框，`viewport_size()` 才是客户区。
        // 各平台对 viewport 的单位并不统一（本机 Windows 给的是物理像素），
        // 所以拿外框 DIP 当尺子：viewport 明显大于外框就说明它没除 scale。
        let scale = window.scale_factor();
        let outer = window.bounds().size;
        // 本机实测：`bounds()` 已经是 DIP（1440 宽窗口在 200% 缩放下报 1440），
        // `viewport_size()` 同样是 DIP。只有某个平台把它报成物理像素时，
        // 才会明显大于外框 DIP，这时才除 scale —— 否则会把 1440 算成 720，
        // 结果页的预览列被误判为"窗口太窄"而永远不显示。
        let outer_dip = (f32::from(outer.width), f32::from(outer.height));
        let vp = window.viewport_size();
        let (mut vw, mut vh) = (f32::from(vp.width), f32::from(vp.height));
        if vw > outer_dip.0 * 1.5 || vh > outer_dip.1 * 1.5 {
            vw /= scale;
            vh /= scale;
        }
        let f = (vw.min(outer_dip.0), vh.min(outer_dip.1));
        // 标题栏是自绘的、算在客户区里：页面可用的高度要减掉它，
        // 否则对比页按 win_h 算出来的图片区会比真实可视区高 36 px。
        let f = (f.0, (f.1 - TITLEBAR_H).max(0.));
        if std::env::var("SOLISHADOW_DEBUG").is_ok() && !self.debug_once {
            self.debug_once = true;
            let _ = std::fs::write(
                std::env::temp_dir().join("solishadow-geom.txt"),
                format!(
                    "scale={scale} outer_px={:?}x{:?} outer_dip={:?}x{:?} vp_raw={:?}x{:?} -> frame={:?}x{:?}\n",
                    outer.width, outer.height, outer_dip.0, outer_dip.1,
                    vp.width, vp.height, f.0, f.1
                ),
            );
        }
        if (self.frame.0 - f.0).abs() > 0.5 || (self.frame.1 - f.1).abs() > 0.5 {
            self.frame = f;
        }
        // 行用 flex_1 + overflow_hidden：`overflow: hidden` 会把 flex 子项的自动最小尺寸
        // 变成 0，行才肯收缩，执行条才留得住空间（只写 min_h_0 不够，子项仍按内容顶）。
        let shell = v_flex()
            .size_full()
            .min_h_0()
            .bg(t.background)
            .text_color(t.foreground)
            .child(render_titlebar(window, cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .w_full()
                    .min_w_0()
                    .items_stretch()
                    .child(self.render_nav(cx))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .overflow_hidden()
                            .child(self.render_page(window, cx)),
                    ),
            );

        // 执行前确认（dry-run）：盖在整页上，不参与主布局，所以不会引起任何抖动。
        let mut root = div().relative().size_full().min_h_0().child(shell);
        if let Some((x, y, path)) = self.ctx_menu.clone() {
            root = root.child(self.render_ctx_menu(x, y, path, cx));
        }
        if self.confirm_execute {
            root = root.child(self.render_confirm(cx));
        }
        if self.confirm_clear_index {
            root = root.child(self.render_confirm_clear_index(cx));
        }
        root.into_any_element()
    }
}
