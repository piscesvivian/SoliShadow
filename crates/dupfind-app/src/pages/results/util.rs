//! 结果页的纯格式化函数：扩展名、千位分组、哈希前缀与本地时间。

use crate::i18n::t as tr;
use crate::state::*;

/// 哈希只显示前 8 字节：够用来区分组，又不会把卡片撑破。
pub(super) fn short_hash(h: &[u8; 32]) -> String {
    let mut s = String::new();
    for b in &h[..8] {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

pub(super) fn cfg_label(s: &ScanSnapshot) -> String {
    format!(
        "{} · {} · 最小 {}",
        tr(s.confirm.label()),
        if s.images_only { "仅图片" } else { "全部文件" },
        human(s.min_size)
    )
}

pub(super) fn ext_of(g: &crate::state::GroupRow) -> String {
    g.files
        .first()
        .and_then(|f| f.path.extension())
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_uppercase())
        .unwrap_or_else(|| "文件".to_string())
}

pub(super) fn ext_of_file(f: &crate::state::FileRow) -> String {
    f.path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_uppercase())
        .unwrap_or_else(|| "文件".to_string())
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
        return "未知".to_string();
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
