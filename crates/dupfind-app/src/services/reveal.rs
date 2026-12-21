//! 在资源管理器里定位文件：唯一一处直接起 `explorer` 的地方。

use std::path::Path;

/// 打开资源管理器并选中该文件。
///
/// 起不来只说明"定位"这一步没成，不升级成错误：调用方照常记提示即可。
pub(crate) fn reveal(path: &Path) {
    let _ = std::process::Command::new("explorer")
        .arg(format!("/select,{}", path.display()))
        .spawn();
}
