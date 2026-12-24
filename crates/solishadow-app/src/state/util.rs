//! 纯函数：字节 / 时长的写法人话，阶段下标，以及索引的默认落点。
use std::path::PathBuf;
use std::time::Duration;

use solishadow_core::Stage;

/// CSV 字段转义：含逗号/引号/换行就加引号，内部引号翻倍。
pub(crate) fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub fn human(n: u64) -> String {
    const U: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024.0 && i < U.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{v:.0} {}", U[i])
    } else {
        format!("{v:.1} {}", U[i])
    }
}

/// 时长按 "2 分 10 秒" 的口径写，扫描页与预计开销都用它。
///
/// 单位也走词典：英文界面下同一条时间不能半句中文（"用时 4 分 38 秒"）。
pub fn human_duration(d: Duration) -> String {
    use crate::i18n::tf;
    let s = d.as_secs();
    if s < 60 {
        tf("{} 秒", &[&s])
    } else if s < 3600 {
        tf("{} 分 {} 秒", &[&(s / 60), &(s % 60)])
    } else {
        tf("{} 小时 {} 分", &[&(s / 3600), &((s % 3600) / 60)])
    }
}

/// 预览/导出的短哈希：前 8 字节即 16 位十六进制。
pub fn stage_index(s: Stage) -> usize {
    match s {
        Stage::Enumerate => 0,
        Stage::Prefix => 1,
        Stage::Full => 2,
        Stage::Verify => 3,
    }
}

/// 索引文件的默认落点：`%LOCALAPPDATA%\solishadow\index.db`（SQLite 库）。
pub fn default_index_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("solishadow").join("index.db")
}

/// 上一版的二进制索引 `index.bin`：格式不再兼容，打开新库时顺手删掉，
/// 免得磁盘上留一份永远不会再被读到的几十 MB 文件。
pub fn legacy_index_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("solishadow").join("index.bin")
}
