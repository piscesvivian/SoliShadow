//! 把应用图标嵌进可执行文件资源。
//!
//! Windows 端 gpui 不给窗口设图标：它在启动时用 `LoadImageW(module, ID 1)` 从
//! **exe 资源**取 HICON，再注册窗口类。所以窗口左上角、任务栏、Alt+Tab 上看到的
//! 都是这里的 ID 1 图标；图源见 `design/icon/app-icon.svg`，多尺寸 ICO 由
//! `pwsh tools/make-icon.ps1` 生成。

fn main() {
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=assets/app-icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let _ = embed_resource::compile("app.rc", embed_resource::NONE);
    }
}
