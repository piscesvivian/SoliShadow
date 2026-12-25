//! 规则链的顺序与"未知尺寸"的处理。

use std::cmp::Ordering;

use super::judge::compare_files;
use super::model::RuleState;
use super::rows::FileRow;

    use std::collections::{HashMap, HashSet};
    use std::path::PathBuf;

    use super::judge::{best_index, deciding_rule};
    use super::model::KeepRule;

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

    #[test]
    fn deciding_rule_names_the_rule_that_beat_the_runner_up() {
        // 两带标记的副本互相打平，胜者真正赢的是"最接近的对手"，
        // 所以答案必须是「无副本标记」这一条，而不是"名字更短"。
        let mut rules = RuleState::default();
        rules.protect = false;
        rules.pixels = false;
        rules.older = false;
        let none = unprotected();
        let dims: HashMap<PathBuf, Option<(u32, u32)>> = HashMap::new();
        let files = vec![
            file("IMG (1).jpg"),
            file("IMG (2).jpg"),
            file("IMG.jpg"),
        ];
        let best = best_index(&files, &rules, &none, &dims);
        assert_eq!(best, 2, "无标记的那份该留下");
        assert_eq!(
            deciding_rule(&files, best, &rules, &none, &dims),
            Some(KeepRule::Marker)
        );
    }

    #[test]
    fn deciding_rule_reports_none_when_the_whole_chain_ties() {
        // 同长度、都无标记、不比较像素与时间：链上分不出高下，只能算扫描顺序。
        let rules = RuleState {
            marker: true,
            short: true,
            protect: false,
            pixels: false,
            older: false,
        };
        let none = unprotected();
        let dims: HashMap<PathBuf, Option<(u32, u32)>> = HashMap::new();
        let files = vec![file("aa.jpg"), file("bb.jpg")];
        let best = best_index(&files, &rules, &none, &dims);
        assert_eq!(deciding_rule(&files, best, &rules, &none, &dims), None);
    }
