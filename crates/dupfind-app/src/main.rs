//! dupfind 桌面端入口。界面与状态在 [`ui`] / [`state`]。

mod state;
mod thumbs;
mod ui;

use gpui_kit::component::ActiveTheme;
use gpui_kit::*;

use state::AppState;

struct Shell {
    app: Entity<AppState>,
}

impl Shell {
    fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let app = cx.new(AppState::new);
        Self { app }
    }
}

impl Render for Shell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _ = cx.theme();
        div().size_full().child(self.app.clone())
    }
}

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            // 原型定稿是深色，跟随系统会让它在浅色桌面上变得不像原型。
            gpui_kit::component::Theme::update(cx, |theme| {
                theme.mode = gpui_kit::component::ThemeMode::Dark;
            });
            // 开窗尺寸不能写死：这台机是 1920×1080 @200%，逻辑只有 960×540，
            // 写死 1440 会被系统裁到 726 宽，三栏直接溢出。
            let disp = cx
                .primary_display()
                .map(|d| d.bounds().size)
                .unwrap_or_else(|| gpui::size(px(960.), px(540.)));
            let win = gpui::WindowBounds::centered(
                None,
                gpui::size(disp.width * 0.92, disp.height * 0.92),
                cx,
            );
            gpui_kit::open_window(
                WindowOptions {
                    titlebar: Some(gpui::TitlebarOptions {
                        title: Some("重影 — 图片查重".into()),
                        ..Default::default()
                    }),
                    window_bounds: Some(win),
                    ..Default::default()
                },
                cx,
                |window, cx| cx.new(|cx| Shell::new(window, cx)),
            )
            .detach_and_log_err(cx);
        });
}
