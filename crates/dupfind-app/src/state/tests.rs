//! 规则链的顺序与"未知尺寸"的处理。

use std::cmp::Ordering;

use super::judge::compare_files;
use super::model::RuleState;
use super::rows::FileRow;

    use std::collections::{HashMap, HashSet};
    use std::path::PathBuf;

    fn file(name: &str) -> FileRow {
        FileRow::from_path(PathBuf::from(name), 1024)
    }

    fn pixels_only() -> RuleState {
        RuleState {
            marker: false,
            short: false,
            protect: false,
            pixels: true,
            older: false,
        }
    }

    fn unprotected() -> HashSet<PathBuf> {
        HashSet::new()
    }

    #[test]
    fn pixels_rule_prefers_higher_resolution() {
        let mut dims: HashMap<PathBuf, Option<(u32, u32)>> = HashMap::new();
        dims.insert(PathBuf::from("a.jpg"), Some((100, 100)));
        dims.insert(PathBuf::from("b.jpg"), Some((4000, 3000)));
        let (a, b) = (file("a.jpg"), file("b.jpg"));
        let rules = pixels_only();
        let none = unprotected();
        assert!(
            compare_files(&a, &b, &rules, &none, &dims) == Ordering::Greater,
            "低分辨率应该让位"
        );
        assert!(compare_files(&b, &a, &rules, &none, &dims) == Ordering::Less);
    }

    #[test]
    fn pixels_rule_lets_unknown_lose_but_ties_with_unknown() {
        let mut dims: HashMap<PathBuf, Option<(u32, u32)>> = HashMap::new();
        dims.insert(PathBuf::from("a.jpg"), Some((800, 600)));
        dims.insert(PathBuf::from("b.jpg"), None);
        let (a, b, c) = (file("a.jpg"), file("b.jpg"), file("c.jpg"));
        let rules = pixels_only();
        let none = unprotected();
        assert!(
            compare_files(&a, &b, &rules, &none, &dims) == Ordering::Less,
            "知道尺寸的优先于不知道的"
        );
        // c 与 b 都没有尺寸：规则打平，交给下一条（这里没有下一条，返回相等）。
        assert!(compare_files(&b, &c, &rules, &none, &dims) == Ordering::Equal);
    }

    #[test]
    fn rule_chain_is_ordered_marker_before_pixels() {
        // 副本标记在第 1 条：带标记的那份即使像素更高也让位。
        let mut rules = RuleState::default();
        rules.pixels = true;
        let mut dims: HashMap<PathBuf, Option<(u32, u32)>> = HashMap::new();
        dims.insert(PathBuf::from("IMG.jpg"), Some((100, 100)));
        dims.insert(PathBuf::from("IMG (1).jpg"), Some((4000, 3000)));
        let (a, b) = (file("IMG (1).jpg"), file("IMG.jpg"));
        let none = unprotected();
        assert!(
            compare_files(&a, &b, &rules, &none, &dims) == Ordering::Greater,
            "副本标记先分出胜负，像素规则轮不到"
        );
    }
