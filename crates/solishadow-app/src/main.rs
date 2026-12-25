//! solishadow 桌面端入口。界面在 [`app`]（根视图）与 [`pages`]（各页），状态在 [`state`]。
//!
//! 发行版是 GUI 子系统：双击不弹控制台。debug 与 driver 构建保留控制台，
//! 调试日志与自动化管道的输出都还看得见。
#![cfg_attr(
    all(not(debug_assertions), not(feature = "driver")),
    windows_subsystem = "windows"
)]

mod app;
mod brand;
mod components;
mod i18n;
mod ops;
mod pages;
mod palette;
mod prefs;
mod services;
mod similar;
mod state;
mod thumbs;

use gpui_kit::component::ActiveTheme;
use gpui_kit::*;

use state::AppState;

struct Shell {
    app: Entity<AppState>,
}

impl Shell {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let app = cx.new(AppState::new);
        // 演示 / 自动化截图用：SOLISHADOW_DEMO=<目录> 直接开扫，SOLISHADOW_PAGE=<页> 指定落点。
        // 两者都不设时就是正常启动，行为不变。
        let demo = std::env::var("SOLISHADOW_DEMO").ok().filter(|s| !s.is_empty());
        let page = std::env::var("SOLISHADOW_PAGE").ok();
        // SOLISHADOW_DEMO_SETUP=1：验收专用，把扫描设置页灌成与原型一致的示例数据（不扫描）。
        let seed_setup = std::env::var("SOLISHADOW_DEMO_SETUP").is_ok();
        // SOLISHADOW_DEMO_RESULTS=1：同上，把结果页灌成原型里的 18 组示例数据。
        let seed_results = std::env::var("SOLISHADOW_DEMO_RESULTS").is_ok();
        // SOLISHADOW_DEMO_PROGRESS=1：同上，把进度页灌成"全量校验进行中"的示例状态。
        let seed_progress = std::env::var("SOLISHADOW_DEMO_PROGRESS").is_ok();
        // SOLISHADOW_DEMO_CACHE=1：同上，把缓存页灌成原型里的索引口径与一条删除记录。
        let seed_cache = std::env::var("SOLISHADOW_DEMO_CACHE").is_ok();
        // SOLISHADOW_PROTECT=<目录>：同样只给演示与自动化用，预置一条保护区记录，
        // 免得自动化验收为了看一个保护区标签去点系统文件夹选择器。
        let protect = std::env::var("SOLISHADOW_PROTECT").ok().filter(|s| !s.is_empty());
        // 快捷键：观察已解析的按键，J/K 切组、X 改判、Ctrl+Z / Ctrl+Shift+Z 撤销重做。
        // 用 observer 而不是 key bindings，是为了让搜索框拿到焦点时自动让位（state 里判断）。
        let keys = app.clone();
        cx.observe_keystrokes(move |_shell, event, window, cx| {
            let ks = &event.keystroke;
            let key = ks.key.to_lowercase();
            let ctrl = ks.modifiers.control || ks.modifiers.platform;
            let shift = ks.modifiers.shift;
            // 搜索框是否持有焦点：直接问焦点系统，不依赖事件订阅。
            let searching = {
                let s = keys.read(cx);
                s.results
                    .search
                    .as_ref()
                    .map(|input| input.read(cx).focus_handle(cx).is_focused(window))
                    .unwrap_or(false)
            };
            let _ = keys.update(cx, |s, cx| {
                s.results.search_focused = searching;
                s.handle_key(&key, ctrl, shift, cx);
            });
        })
        .detach();
        app.update(cx, |s, cx| {
            // 「跟随系统」只有窗口知道答案：先读系统外观，再把主题定下来。
            s.system_dark = !matches!(
                window.appearance(),
                gpui_kit::WindowAppearance::Light | gpui_kit::WindowAppearance::VibrantLight
            );
            s.apply_theme_mode(cx);
            // 搜索框必须在渲染之外建：InputState 需要 Window，且订阅要在建实体时挂上。
            s.init_search(window, cx);
            if let Some(dir) = protect {
                s.protected.insert(std::path::PathBuf::from(dir));
            }
            if seed_setup {
                s.seed_setup_demo();
                cx.notify();
            }
            if seed_results {
                s.seed_results_demo();
                // 灌完数据直接落在结果页：验收只看这一页的几何。
                s.page = state::Page::Results;
                cx.notify();
            }
            if seed_progress {
                s.seed_progress_demo();
                s.page = state::Page::Progress;
                cx.notify();
            }
            if seed_cache {
                s.seed_cache_demo();
                s.page = state::Page::Cache;
                cx.notify();
            }
            if let Some(dir) = demo {
                // 多个位置用 `;` 分隔：截图脚本要一次扫两三个真实目录，只给一个值不够。
                for part in dir.split(';').map(str::trim).filter(|p| !p.is_empty()) {
                    s.roots.push(std::path::PathBuf::from(part));
                }
                // SOLISHADOW_DEMO_HOLD=1：只把位置填进去、停在扫描设置页，
                // 由驱动脚本自己点「开始扫描」，这样一进程能抓齐 设置 → 进度 → 结果。
                if std::env::var("SOLISHADOW_DEMO_HOLD").is_err() {
                    s.start_scan(cx);
                } else {
                    s.page = state::Page::Setup;
                    cx.notify();
                }
            } else if let Some(p) = page.as_deref() {
                s.page = match p {
                    "progress" => state::Page::Progress,
                    "results" => state::Page::Results,
                    "cache" => state::Page::Cache,
                    "settings" => state::Page::Settings,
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
    // 单文件发行版：带参数就是命令行，双击（无参数）才是界面。
    // 这样发布只有一个 solishadow.exe，不用再配第二个可执行文件。
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        attach_parent_console();
        std::process::exit(solishadow_cli::main_entry(&args));
    }

    gpui_kit::application()
        // `Assets` 只嵌入组件库默认用到的那一批（default-icons.txt），
        // 锁形开关用的 lock / lock-open 在完整目录里，不在默认包里：
        // 挂 `Assets` 时 `IconName::Lock` 解析不到，画出来是空白方块。
        .with_assets(gpui_kit::assets::AllAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            // 主题与语言来自本机配置（config.toml），默认跟随系统 + 中文，与定稿原型一致。
            // SOLISHADOW_THEME=auto/light/dark、SOLISHADOW_LANG=en/zh 仅供截图回归强制切换，不落盘。
            // 旧名时期的 `%LOCALAPPDATA%\dupfind` 整目录搬到 `solishadow`，索引与保护区都跟着走。
            prefs::migrate_legacy_dir();
            let mut prefs = prefs::Prefs::boot();
            match std::env::var("SOLISHADOW_THEME").as_deref() {
                Ok(v) => {
                    if let Some(t) = prefs::ThemePref::from_key(v) {
                        prefs.theme = t;
                    }
                }
                _ => {}
            }
            match std::env::var("SOLISHADOW_LANG").as_deref() {
                Ok("en") => prefs.en = true,
                Ok("zh") => prefs.en = false,
                _ => {}
            }
            prefs.apply();
            // 「跟随系统」要等窗口建好才知道系统是深还是浅，这里只处理显式两档。
            if prefs.theme != prefs::ThemePref::Auto {
                let dark = prefs.theme == prefs::ThemePref::Dark;
                gpui_kit::component::Theme::update(cx, |theme| {
                    theme.mode = if dark {
                        gpui_kit::component::ThemeMode::Dark
                    } else {
                        gpui_kit::component::ThemeMode::Light
                    };
                });
                gpui_kit::component::Theme::update(cx, |theme| {
                    palette::apply(theme, dark);
                });
            }
            // 开窗尺寸不能写死：这台机是 1920×1080 @200%，逻辑只有 960×540，
            // 写死 1440 会被系统裁到 726 宽，三栏直接溢出。
            let disp = cx
                .primary_display()
                .map(|d| d.bounds().size)
                .unwrap_or_else(|| gpui::size(px(960.), px(540.)));
            // SOLISHADOW_QUIET=1：直接开在屏幕外，人眼看不到窗口、也不抢焦点。
            // 自动化截图靠它——先把窗口建在 (-20000,-20000)，而不是开在中间再挪走，
            // 后者会闪一下，正是"一直弹窗"的来源。
            let quiet = std::env::var("SOLISHADOW_QUIET").is_ok();
            // SOLISHADOW_SIZE=1280x800：指定逻辑尺寸，用来在 960×540 的缩放下验证大屏布局。
            let mut want = gpui::size(disp.width * 0.92, disp.height * 0.92);
            if let Ok(s) = std::env::var("SOLISHADOW_SIZE") {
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
                    // `appears_transparent` 关掉系统标题栏，把整个客户区交给我们：
                    // 自绘标题栏见 `app/titlebar.rs`；窗口仍带 WS_THICKFRAME，
                    // 缩放手势与系统快捷键（Win+方向键、Alt+Space、Alt+F4）不变。
                    // 任务栏与 Alt+Tab 的图标来自可执行文件资源（见 `app.rc`，
                    // Windows 端 gpui 用 LoadImageW 取 ID 1 注册窗口类）。
                    titlebar: Some(gpui::TitlebarOptions {
                        title: Some("孤影 — 图片去重".into()),
                        appears_transparent: true,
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

/// 发行版是 GUI 子系统（双击不弹黑框），进程默认没有控制台。
/// 从 cmd / PowerShell 里带参数调用时，把自己挂到父进程的控制台上——
/// 否则 CLI 的 println! / eprintln! 会直接消失，用户只看到"什么都没发生"。
#[cfg(windows)]
fn attach_parent_console() {
    use std::ffi::c_void;

    // 这些常量来自 Win32 头文件；-11 / -12 用 u32 表示（STD_OUTPUT_HANDLE / STD_ERROR_HANDLE）。
    const ATTACH_PARENT_PROCESS: u32 = 0xFFFF_FFFF;
    const GENERIC_READ: u32 = 0x8000_0000;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const FILE_SHARE_READ: u32 = 0x0000_0001;
    const FILE_SHARE_WRITE: u32 = 0x0000_0002;
    const OPEN_EXISTING: u32 = 3;
    const STD_OUTPUT_HANDLE: u32 = 0xFFFF_FFF5;
    const STD_ERROR_HANDLE: u32 = 0xFFFF_FFF4;

    unsafe extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
        fn GetStdHandle(std_handle: u32) -> isize;
        fn CreateFileW(
            file_name: *const u16,
            desired_access: u32,
            share_mode: u32,
            security_attributes: *const c_void,
            creation_disposition: u32,
            flags_and_attributes: u32,
            template_file: isize,
        ) -> isize;
        fn SetStdHandle(std_handle: u32, handle: isize) -> i32;
    }

    unsafe {
        // 从 cmd / PowerShell 里启动时，父进程的标准句柄本来就继承过来了（重定向到管道也算），
        // 这时什么都别做：一旦改成直接写 CONOUT$，管道和 > 重定向就收不到输出了。
        let inherited = GetStdHandle(STD_OUTPUT_HANDLE);
        if inherited != 0 && inherited != -1 {
            return;
        }
        // 只有在完全没有 stdout（例如从某些启动器拉起）时才挂到父控制台。
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        let name: Vec<u16> = "CONOUT$\0".encode_utf16().collect();
        for which in [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
            let handle = CreateFileW(
                name.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                0,
                0,
            );
            // CreateFileW 失败返回 -1（INVALID_HANDLE_VALUE），此时保留原句柄。
            if handle != -1 {
                SetStdHandle(which, handle);
            }
        }
    }
}

#[cfg(not(windows))]
fn attach_parent_console() {}
