//! T4 之前的"谁是原件"排序：名字更短、没有副本标记的优先。
//!
//! 内核只给出**建议**顺序（组内第一项），用户随时可以改判；
//! 这里不碰文件，也不做删除决定。
//!
//! 判据按用户的偏好排：没有括号编号 > 没有 `_1`/`-2` 这类尾随编号 > 没有 copy/副本 字样 > 名字更短。

use std::cmp::Ordering;
use std::path::Path;

use crate::model::FileEntry;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Marker {
    /// `IMG_1234.jpg` —— 干净名字
    None = 0,
    /// `photo copy 2.jpg`
    Word = 1,
    /// `photo_1.jpg` / `photo-2.jpg` / `photo 3.jpg`
    TrailingNumber = 2,
    /// `photo (1).jpg` / `photo（1）.jpg`
    BracketNumber = 3,
}

/// 看文件名（不含扩展名）里有没有"这是副本"的痕迹。
pub fn copy_marker(name: &str) -> Marker {
    let stem = Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(name);
    let lower = stem.to_lowercase();

    if lower.contains("副本") || lower.contains("复制") || lower.contains("copy") {
        return Marker::Word;
    }

    // 末尾的括号编号：(1) （1） [1] ［1］
    // 用 char 而不是字节切片：全角括号是 3 字节，按字节算会切在字符中间。
    let chars: Vec<char> = stem.trim_end().chars().collect();
    if let Some(&last) = chars.last() {
        let (close, open) = match last {
            ')' => (')', '('),
            '）' => ('）', '（'),
            ']' => (']', '['),
            '］' => ('］', '［'),
            _ => ('\0', '\0'),
        };
        if close != '\0' {
            if let Some(pos) = chars.iter().rposition(|&c| c == open) {
                let inner: String = chars[pos + 1..chars.len() - 1].iter().collect();
                if !inner.is_empty() && inner.chars().all(|c| c.is_ascii_digit()) {
                    return Marker::BracketNumber;
                }
            }
        }
    }

    // 末尾的分隔符 + 数字：_1 -2 " 3"
    let bytes = chars.as_slice();
    let mut i = bytes.len();
    while i > 0 && bytes[i - 1].is_ascii_digit() {
        i -= 1;
    }
    if i < bytes.len() && i > 0 {
        let sep = bytes[i - 1];
        if sep == '_' || sep == '-' || sep == ' ' {
            // "photo 2024" 这种更像年份，不算副本标记
            let digits = bytes.len() - i;
            if digits <= 2 {
                return Marker::TrailingNumber;
            }
        }
    }

    Marker::None
}

/// 组内排序：越靠前越像原件。
pub fn rank(a: &FileEntry, b: &FileEntry) -> Ordering {
    let na = a.path.file_name().and_then(|s| s.to_str()).unwrap_or("");
    let nb = b.path.file_name().and_then(|s| s.to_str()).unwrap_or("");
    copy_marker(na)
        .cmp(&copy_marker(nb))
        // 名字更短的优先（"更短"指字符数，不是字节数）
        .then_with(|| na.chars().count().cmp(&nb.chars().count()))
        // 再按目录深度浅的优先：同一张图多个副本时，浅层通常是原地
        .then_with(|| depth(&a.path).cmp(&depth(&b.path)))
        .then_with(|| a.path.cmp(&b.path))
}

fn depth(p: &Path) -> usize {
    p.components().count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::SystemTime;

    fn entry(p: &str) -> FileEntry {
        FileEntry {
            path: PathBuf::from(p),
            size: 1,
            mtime: Some(SystemTime::UNIX_EPOCH),
        }
    }

    fn best_order(names: &[&str]) -> Vec<String> {
        let mut v: Vec<FileEntry> = names.iter().map(|n| entry(n)).collect();
        v.sort_by(rank);
        v.into_iter()
            .map(|f| f.path.to_string_lossy().to_string())
            .collect()
    }

    #[test]
    fn marker_detection() {
        assert_eq!(copy_marker("IMG_1234.jpg"), Marker::None);
        assert_eq!(copy_marker("photo (1).jpg"), Marker::BracketNumber);
        assert_eq!(copy_marker("photo（2）.JPG"), Marker::BracketNumber);
        assert_eq!(copy_marker("photo_1.jpg"), Marker::TrailingNumber);
        assert_eq!(copy_marker("photo-2.jpg"), Marker::TrailingNumber);
        assert_eq!(copy_marker("photo copy 2.jpg"), Marker::Word);
        assert_eq!(copy_marker("文件 - 副本.jpg"), Marker::Word);
        // 年份不该被当成副本序号
        assert_eq!(copy_marker("会议 2024.jpg"), Marker::None);
    }

    #[test]
    fn plain_name_wins_over_copies() {
        let order = best_order(&[
            "photo (1).jpg",
            "photo.jpg",
            "photo_1.jpg",
            "photo copy.jpg",
        ]);
        assert_eq!(order[0], "photo.jpg");
    }

    #[test]
    fn copy_marker_beats_short_name() {
        // IMG_1 名字更短，但带 _1 副本标记 —— 用户要的是"没标记的那份"留下，
        // 所以标记的优先级高于长度。
        let order = best_order(&["IMG_20240101_abcdef.jpg", "IMG_1.jpg"]);
        assert_eq!(order[0], "IMG_20240101_abcdef.jpg");
    }

    #[test]
    fn shorter_wins_when_both_clean() {
        let order = best_order(&["上海外滩-夜景终稿.jpg", "外滩.jpg"]);
        assert_eq!(order[0], "外滩.jpg");
    }
}
