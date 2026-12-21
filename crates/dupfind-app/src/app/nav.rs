//! 左侧导航与页面路由：三个步骤 + 旁挂的设置页，点谁就切谁。

use gpui_kit::component::sidebar::{Sidebar, SidebarMenu, SidebarMenuItem};
use gpui_kit::component::{Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::NAV_W;
use super::tokens::tokens;
use crate::i18n::t as tr;
use crate::state::{AppState, Page};

impl AppState {
    /// 全局导航：组件库的 `Sidebar`（WinUI 式导航面板），折叠/展开、条目 hover
    /// 与选中态、图标槽位都由组件负责，这里只给品牌、条目与底部说明。
    pub(super) fn render_nav(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens(cx);
        let this = cx.entity();

        let mut menu = SidebarMenu::new();
        let stale = self.is_stale();
        let scanning = self.scanning;
        let ever = self.ever_scanned;
        let has_results = !self.groups.is_empty();
        for (ix, page) in Page::ALL.into_iter().enumerate() {
            let entity = this.clone();
            // 步骤状态：✓ 完成 / ● 进行中；结果过期时结果项带琥珀点。
            let mark: Option<(&'static str, Hsla)> = match page {
                Page::Setup if ever => Some(("✓", t.muted_foreground)),
                Page::Progress if scanning => Some(("●", t.primary)),
                Page::Progress if ever => Some(("✓", t.muted_foreground)),
                Page::Results if stale => Some(("●", t.warn)),
                Page::Results if has_results => Some(("✓", t.muted_foreground)),
                _ => None,
            };
            let icon = match page {
                Page::Setup => IconName::Folder,
                Page::Progress => IconName::LoaderCircle,
                Page::Results => IconName::Copy,
                Page::Cache => IconName::HardDrive,
                Page::Settings => IconName::Settings,
            };
            let mut item = SidebarMenuItem::new(tr(page.title()))
                .id(("nav", ix))
                .icon(icon)
                .active(self.page == page)
                .on_click(move |_, _, app| {
                    let _ = entity.update(app, |state, cx| {
                        state.page = page;
                        cx.notify();
                    });
                });
            if let Some((glyph, color)) = mark {
                item = item.suffix(move |_, _| {
                    div().text_xs().text_color(color).child(glyph.to_string())
                });
            }
            menu = menu.child(item);
        }

        Sidebar::new("rail")
            // 展开态宽度对齐原型 `.rail.wide`（186）。
            .w(px(NAV_W))
            .header(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .size(px(24.))
                            .rounded(px(6.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(t.primary)
                            .text_color(t.primary_fg)
                            .text_xs()
                            .child("重"),
                    )
                    .child(div().text_sm().child(tr("重影"))),
            )
            .footer(
                v_flex().w_full().gap_2().child(
                    // 设置是旁挂页：不占主流程的三个步骤，所以放在导航底部。
                    h_flex()
                        .id("open-settings")
                        .test_support()
                        .aria_label(tr("设置"))
                        .w_full()
                        .min_w_0()
                        .gap_2()
                        .items_center()
                        .px_2()
                        .py_1p5()
                        .rounded(px(4.))
                        .text_sm()
                        .text_color(if self.page == Page::Settings {
                            t.foreground
                        } else {
                            t.muted_foreground
                        })
                        .when(self.page == Page::Settings, |s| s.bg(t.muted))
                        .hover(|s| s.bg(t.muted).text_color(t.foreground))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.page = Page::Settings;
                            cx.notify();
                        }))
                        .child(
                            Icon::new(IconName::Settings)
                                .with_size(px(16.))
                                .text_color(if self.page == Page::Settings {
                                    t.primary
                                } else {
                                    t.muted_foreground
                                }),
                        )
                        .child(div().child(tr("设置"))),
                ),
            )
            .child(menu)
            .into_any_element()
    }

    pub(super) fn render_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if matches!(self.page, Page::Results) && self.cmp.current.is_some() {
            return self.render_compare(cx);
        }
        match self.page {
            Page::Setup => self.render_setup(cx),
            Page::Progress => self.render_progress(cx),
            Page::Results => self.render_results(window, cx),
            Page::Cache => self.render_cache(cx),
            Page::Settings => self.render_settings(cx),
        }
    }
}
