//! 结果页的纯格式化函数：扩展名、千位分组、哈希前缀与本地时间。

use std::path::{Component, Path};

use crate::i18n::t as tr;
use crate::i18n::tf;
use crate::state::*;

fn normal_parts(path: &Path) -> Vec<String> {
    path.components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().to_string()),
            _ => None,
        })
        .collect()
}

fn drive_of(path: &Path) -> Option<String> {
    path.components().find_map(|c| match c {
        Component::Prefix(p) => Some(p.as_os_str().to_string_lossy().to_string()),
        _ => None,
    })
}

/// 目录只留盘符 + 末 `keep` 级：卡宽有限，从开头截会把最有区分度的父目录截掉。
///
/// 原型用 `direction:rtl` 达到同样效果；GPUI 没有 rtl 截断，先把字符串算好再交给 `truncate`。
pub(crate) fn tail_dir(dir: &str, keep: usize) -> String {
    let path = Path::new(dir);
    let parts = normal_parts(path);
    let drive = drive_of(path);
    if parts.len() <= keep {
        return dir.to_string();
    }
    let tail = parts[parts.len() - keep..].join("\\");
    match drive {
        Some(d) => format!("{d}\\…\\{tail}"),
        None => format!("…\\{tail}"),
    }
}

/// 一行文件在界面上的完整原始路径：`dir` + 文件名，不做任何省略。
///
/// 展示用 `dir` / `name` 而不是 `path`：演示数据把 `path` 指向临时样张以便真的读出
/// 缩略图与分辨率，但给用户看的仍是原型里的原始位置；真实扫描时两者本来就一致。
/// 省略交给控件（`text_ellipsis_start` / `truncate`），tooltip 再给这一整串。
pub(crate) fn full_path(f: &crate::state::FileRow) -> String {
    if f.dir.is_empty() {
        f.name.clone()
    } else {
        format!("{}\\{}", f.dir.trim_end_matches('\\'), f.name)
    }
}

/// 完整路径的单行中间省略：盘符 + `…` + 末 `keep` 级目录 + 文件名。
pub(crate) fn middle_path(path: &Path, keep: usize) -> String {
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let dirs = path
        .parent()
        .map(normal_parts)
        .unwrap_or_default();
    let drive = drive_of(path);
    if dirs.len() <= keep {
        return path.to_string_lossy().to_string();
    }
    let tail = dirs[dirs.len() - keep..].join("\\");
    match drive {
        Some(d) => format!("{d}\\…\\{tail}\\{name}"),
        None => format!("…\\{tail}\\{name}"),
    }
}

/// 按可用字符数截哈希：预览列变宽就多显示几位，不写死 16。
pub(crate) fn hash_prefix(h: &[u8; 32], chars: usize) -> String {
    let full: String = h.iter().map(|b| format!("{b:02x}")).collect();
    let take = chars.clamp(8, full.len());
    format!("{}…", &full[..take])
}

pub(super) fn cfg_label(s: &ScanSnapshot) -> String {
    tf(
        "{} · {} · 最小 {}",
        &[
            &tr(s.confirm.label()),
            &if s.images_only {
                tr("仅图片")
            } else {
                tr("全部文件")
            },
            &human(s.min_size),
        ],
    )
}

pub(super) fn ext_of(g: &crate::state::GroupRow) -> String {
    g.files
        .first()
        .and_then(|f| f.path.extension())
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_uppercase())
        .unwrap_or_else(|| tr("文件").to_string())
}

pub(super) fn ext_of_file(f: &crate::state::FileRow) -> String {
    f.path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_uppercase())
        .unwrap_or_else(|| tr("文件").to_string())
}

/// 数字按千位分组，闸门清单里的 12847 读起来比 12847 快得多。
pub(super) fn num(n: u64) -> String {    let s = n.to_string();
    let mut out = String::new();
    for (ix, ch) in s.chars().enumerate() {
        if ix > 0 && (s.len() - ix) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// 秒级时间戳格式化成本地可读时间（不引 chrono：只要"年-月-日 时:分"）。
pub(crate) fn unix_time(secs: u64) -> String {
    if secs == 0 {
        return tr("未知").to_string();
    }
    // 简化算法：按 UTC 拆年月日，误差只在时区，做"什么时候改的"足够。
    let days = secs / 86_400;
    let rem = secs % 86_400;
    let (h, m) = (rem / 3600, (rem % 3600) / 60);
    let (y, mo, d) = civil_from_days(days as i64);
    format!("{y:04}-{mo:02}-{d:02} {h:02}:{m:02}")
}

/// Howard Hinnant 的 days→civil 算法。
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}
