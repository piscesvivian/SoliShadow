//! dupfind 桌面端入口。界面与状态在 [`ui`] / [`state`]。

mod i18n;
mod prefs;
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
        // 演示 / 自动化截图用：DUPDEMO=<目录> 直接开扫，DUP_PAGE=<页> 指定落点。
        // 两者都不设时就是正常启动，行为不变。
        let demo = std::env::var("DUPDEMO").ok().filter(|s| !s.is_empty());
        let page = std::env::var("DUP_PAGE").ok();
        app.update(cx, |s, cx| {
            if let Some(dir) = demo {
                s.roots.push(std::path::PathBuf::from(dir));
                s.start_scan(cx);
            } else if let Some(p) = page.as_deref() {
                s.page = match p {
                    "progress" => state::Page::Progress,
                    "results" => state::Page::Results,
                    "cache" => state::Page::Cache,
                    _ => state::Page::Setup,
                };
                cx.notify();
            }
        });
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
            // 主题与语言来自本机偏好（prefs.txt），默认深色 + 中文，与定稿原型一致。
            // DUP_THEME=light/dark、DUP_LANG=en/zh 仅供截图回归强制切换，不落盘。
            let mut prefs = prefs::Prefs::boot();
            match std::env::var("DUP_THEME").as_deref() {
                Ok("light") => prefs.dark = false,
                Ok("dark") => prefs.dark = true,
                _ => {}
            }
            match std::env::var("DUP_LANG").as_deref() {
                Ok("en") => prefs.en = true,
                Ok("zh") => prefs.en = false,
                _ => {}
            }
            prefs.apply();
            gpui_kit::component::Theme::update(cx, |theme| {
                theme.mode = if prefs.dark {
                    gpui_kit::component::ThemeMode::Dark
                } else {
                    gpui_kit::component::ThemeMode::Light
                };
            });
            // 开窗尺寸不能写死：这台机是 1920×1080 @200%，逻辑只有 960×540，
            // 写死 1440 会被系统裁到 726 宽，三栏直接溢出。
            let disp = cx
                .primary_display()
                .map(|d| d.bounds().size)
                .unwrap_or_else(|| gpui::size(px(960.), px(540.)));
            // DUP_QUIET=1：直接开在屏幕外，人眼看不到窗口、也不抢焦点。
            // 自动化截图靠它——先把窗口建在 (-20000,-20000)，而不是开在中间再挪走，
            // 后者会闪一下，正是"一直弹窗"的来源。
            let quiet = std::env::var("DUP_QUIET").is_ok();
            // DUP_SIZE=1280x800：指定逻辑尺寸，用来在 960×540 的缩放下验证大屏布局。
            let mut want = gpui::size(disp.width * 0.92, disp.height * 0.92);
            if let Ok(s) = std::env::var("DUP_SIZE") {
                let mut it = s.split(['x', 'X', '*']);
                if let (Some(w), Some(h)) = (it.next(), it.next()) {
                    if let (Ok(w), Ok(h)) = (w.trim().parse::<f32>(), h.trim().parse::<f32>()) {
                        want = gpui::size(px(w), px(h));
                    }
                }
            }
            // 注意：不能直接"建在 (-20000,-20000)"——Windows/gpui 会把这种离屏创建
            // 夹回工作区并顺手改尺寸（实测 1280×800 变成 768×530）。
            // 正确做法：先按正常位置建好，再由抓图脚本秒移到屏幕外（PrintWindow 不看层级）。
            let win = gpui::WindowBounds::centered(None, want, cx);
            gpui_kit::open_window(
                WindowOptions {
                    titlebar: Some(gpui::TitlebarOptions {
                        title: Some("重影 — 图片查重".into()),
                        ..Default::default()
                    }),
                    window_bounds: Some(win),
                    focus: !quiet,
                    ..Default::default()
                },
                cx,
                |window, cx| cx.new(|cx| Shell::new(window, cx)),
            )
            .detach_and_log_err(cx);
        });
}
