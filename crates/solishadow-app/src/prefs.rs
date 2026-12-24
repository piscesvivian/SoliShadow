//! 本机配置：外观、界面语言、保护区。
//!
//! 唯一一处：`%LOCALAPPDATA%\solishadow\config.toml`，首次启动写成默认值。
//! 解析与生成一律走 `serde` + `toml`：结构体 derive 出来，缺字段由
//! `#[serde(default)]` 补默认值，不认识的顶层节（用户手写的备注节等）
//! 走 `#[serde(flatten)]` 原样带回去，不在保存时删掉。
//!
//! 读的时候还要进全局原子量：`tokens()` 和 `i18n::t()` 在整棵渲染树里被调用几十次，
//! 每次沿 `Context` 往下传偏好会把每个签名都污染一遍。

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

static EN: AtomicBool = AtomicBool::new(false);

/// 主题三态：跟随系统 / 深色 / 浅色。
///
/// 「跟随系统」不在启动时缓存成深或浅：系统在程序运行期间被改过之后，
/// 只有窗口自己知道当前外观，所以分辨率交给 UI 层（`window.appearance()`）。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemePref {
    #[default]
    Auto,
    Dark,
    Light,
}

impl ThemePref {
    pub const ALL: [ThemePref; 3] = [ThemePref::Auto, ThemePref::Dark, ThemePref::Light];

    pub fn label(self) -> &'static str {
        match self {
            ThemePref::Auto => "跟随系统",
            ThemePref::Dark => "深色",
            ThemePref::Light => "浅色",
        }
    }

    /// 解析环境变量值：`auto` / `dark` / `light`。
    pub fn from_key(s: &str) -> Option<Self> {
        match s.trim() {
            "auto" => Some(ThemePref::Auto),
            "dark" => Some(ThemePref::Dark),
            "light" => Some(ThemePref::Light),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Prefs {
    pub theme: ThemePref,
    pub en: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            theme: ThemePref::Auto,
            en: false,
        }
    }
}

impl Prefs {
    /// 把偏好装进全局，并落盘。渲染下一帧就是新主题/新语言。
    pub fn apply(self) {
        EN.store(self.en, Ordering::Relaxed);
        self.save();
    }

    /// 启动时读：文件不存在就用默认值（跟随系统 + 中文，与定稿原型一致）。
    pub fn load(self) -> Self {
        let me = load_prefs_at(&base_dir(), self);
        me.apply();
        me
    }

    pub fn save(self) {
        save_prefs_at(&base_dir(), self);
    }

    pub fn boot() -> Self {
        Self::default().load()
    }
}

pub fn en() -> bool {
    EN.load(Ordering::Relaxed)
}

/// 旧名时期的目录：`solune`（上一个名字）与更早的 `dupfind`，首次以「孤影」启动时
/// 整目录搬到 `solishadow`。按新到旧依次尝试，搬成功就停。
///
/// 整个目录搬（而不是重建）是故意的：索引库和缩略图都在里面，搬完不用重扫一遍；
/// 配置（win、保护区）也一并跟过来，改名不该让用户重新设一遍保护区。
/// 只在启动早期调一次；新目录已存在、或旧目录都不存在就什么都不做。
pub fn migrate_legacy_dir() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let Some(base) = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from) else {
            return;
        };
        migrate_into(&base);
    });
}

/// `migrate_legacy_dir` 的可测内核：把 `base` 下的旧名目录并到 `base/solishadow`。
/// 返回是否真的搬了东西（一个旧目录都没有、或旧目录里没有可搬的项时返回 false）。
///
/// 分两种情况：
/// - 新目录还不存在：整目录一次 rename，最快，索引和缩略图连 inode 都不动；
/// - 新目录已经存在（用户先跑过一次新版本）：逐项搬**缺的**文件，已有的绝不覆盖
///   （例外：对面是 0 字节的占位文件就换掉）。这样旧配置、旧索引不会因为
///   "新目录里已经有几个缩略图" 就整份丢掉。
fn migrate_into(base: &Path) -> bool {
    let new = base.join("solishadow");
    for legacy in ["solune", "dupfind"] {
        let old = base.join(legacy);
        if !old.exists() {
            continue;
        }
        if !new.exists() && std::fs::rename(&old, &new).is_ok() {
            return true;
        }
        if std::fs::create_dir_all(&new).is_err() {
            return false;
        }
        let mut moved = false;
        let Ok(entries) = std::fs::read_dir(&old) else {
            return moved;
        };
        for entry in entries.flatten() {
            let from = entry.path();
            let to = new.join(entry.file_name());
            if to.exists() {
                let empty_target = std::fs::metadata(&to).map(|m| m.len() == 0).unwrap_or(false);
                if !empty_target {
                    continue;
                }
                let _ = std::fs::remove_file(&to);
            }
            if std::fs::rename(&from, &to).is_ok() {
                moved = true;
            } else if std::fs::copy(&from, &to).is_ok() {
                // 跨卷或被占用：复制一份，缓存下次重扫也无所谓。
                moved = true;
            }
        }
        // 只删空目录，搬不动的（被占用的文件）原地留着。
        let _ = std::fs::remove_dir(&old);
        return moved;
    }
    false
}

pub(crate) fn base_dir() -> std::path::PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("solishadow")
}

/// 保护区必须落盘：它是删除决策的唯一否决器，刷新一次就忘掉等于没有。
pub fn load_protected() -> HashSet<PathBuf> {
    load_protected_at(&base_dir())
}

pub fn save_protected(set: &HashSet<PathBuf>) {
    save_protected_at(&base_dir(), set);
}

/// config.toml 的全貌。空文件、缺节、缺键都靠 `#[serde(default)]` 补出来。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Config {
    appearance: Appearance,
    language: Language,
    protected: Protected,
    /// 用户自己加的节 / 键：不认识也原样带回去，保存时不声不响删掉太伤人。
    #[serde(flatten)]
    extra: HashMap<String, toml::Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Appearance {
    theme: ThemePref,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Language {
    lang: Lang,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Lang {
    #[default]
    Zh,
    En,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Protected {
    dirs: Vec<PathBuf>,
}

impl Config {
    fn prefs(&self) -> Prefs {
        Prefs {
            theme: self.appearance.theme,
            en: self.language.lang == Lang::En,
        }
    }

    fn set_prefs(&mut self, prefs: Prefs) {
        self.appearance.theme = prefs.theme;
        self.language.lang = if prefs.en { Lang::En } else { Lang::Zh };
    }
}

/// 写盘时固定加在最前面的说明。`toml::to_string` 只序列化结构，注释得自己带。
const HEADER: &str = "\
# 孤影 · 本机配置
#
# [appearance] theme = \"auto\" 跟随系统 / \"dark\" 深色 / \"light\" 浅色
# [language]   lang  = \"zh\" 中文 / \"en\" 英文
# [protected]  dirs  = [\"D:\\\\Photos\"] 目录前缀匹配，命中即永不纳入待删
#
# 改完后重启生效；界面上的改动也会写回这里（重写时不保留文件里的注释）。
# 删掉本文件即回到默认值：跟随系统 + 中文 + 无保护区。
";

fn config_path_in(dir: &Path) -> PathBuf {
    dir.join("config.toml")
}

fn read_scan(dir: &Path) -> Option<Config> {
    let text = std::fs::read_to_string(config_path_in(dir)).ok()?;
    toml::from_str(&text).ok()
}

fn read_config(dir: &Path) -> Config {
    read_scan(dir).unwrap_or_default()
}

fn write_config_in(dir: &Path, cfg: &Config) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut cfg = cfg.clone();
    cfg.protected.dirs.sort();
    cfg.protected.dirs.dedup();
    let body = toml::to_string_pretty(&cfg)
        .map_err(|e| std::io::Error::other(format!("配置序列化失败：{e}")))?;
    std::fs::write(config_path_in(dir), format!("{HEADER}\n{body}"))
}

fn load_prefs_at(dir: &Path, fallback: Prefs) -> Prefs {
    read_scan(dir).map(|c| c.prefs()).unwrap_or(fallback)
}

fn save_prefs_at(dir: &Path, prefs: Prefs) {
    let mut cfg = read_config(dir); // 只改外观与语言，保护区原样留着
    cfg.set_prefs(prefs);
    let _ = write_config_in(dir, &cfg);
}

fn load_protected_at(dir: &Path) -> HashSet<PathBuf> {
    read_config(dir).protected.dirs.into_iter().collect()
}

fn save_protected_at(dir: &Path, set: &HashSet<PathBuf>) {
    let mut cfg = read_config(dir);
    cfg.protected.dirs = set.iter().cloned().collect();
    let _ = write_config_in(dir, &cfg);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir =
            std::env::temp_dir().join(format!("solishadow-cfg-{}-{tag}-{stamp}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn cfg_with(theme: ThemePref, en: bool, dirs: &[&str]) -> Config {
        Config {
            appearance: Appearance { theme },
            language: Language {
                lang: if en { Lang::En } else { Lang::Zh },
            },
            protected: Protected {
                dirs: dirs.iter().map(PathBuf::from).collect(),
            },
            extra: HashMap::new(),
        }
    }

    #[test]
    fn writes_and_reads_back_all_three_sections() {
        let dir = scratch("roundtrip");
        let cfg = cfg_with(ThemePref::Dark, true, &[r"D:\Photos", r"E:\备份"]);
        write_config_in(&dir, &cfg).unwrap();

        let text = std::fs::read_to_string(config_path_in(&dir)).unwrap();
        assert!(text.starts_with("# 孤影"), "首次落盘要带说明");
        assert!(text.contains("[appearance]"));
        assert!(text.contains("[language]"));
        assert!(text.contains("[protected]"));
        assert_eq!(read_config(&dir), cfg);

        save_prefs_at(
            &dir,
            Prefs {
                theme: ThemePref::Light,
                en: false,
            },
        );
        assert_eq!(
            load_prefs_at(&dir, Prefs::default()).theme,
            ThemePref::Light
        );
        assert_eq!(
            load_protected_at(&dir),
            cfg.protected.dirs.iter().cloned().collect::<HashSet<_>>(),
            "改外观不能把保护区写丢"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unknown_sections_survive_save() {
        let dir = scratch("extra");
        std::fs::write(
            config_path_in(&dir),
            "[appearance]\ntheme = \"dark\"\n\n[mine]\nkeep = 1\n",
        )
        .unwrap();

        save_prefs_at(
            &dir,
            Prefs {
                theme: ThemePref::Light,
                en: true,
            },
        );

        let text = std::fs::read_to_string(config_path_in(&dir)).unwrap();
        assert!(text.contains("[mine]"), "用户自己加的节不能被删");
        assert!(text.contains("keep = 1"));
        assert!(text.contains("theme = \"light\""));
        assert!(text.contains("lang = \"en\""));
        assert_eq!(read_config(&dir).appearance.theme, ThemePref::Light);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dirs_are_written_once_sorted_and_deduped() {
        let dir = scratch("dirs");
        write_config_in(
            &dir,
            &cfg_with(ThemePref::Auto, false, &[r"E:\B", r"D:\A", r"D:\A"]),
        )
        .unwrap();

        let text = std::fs::read_to_string(config_path_in(&dir)).unwrap();
        assert_eq!(text.matches("dirs =").count(), 1);
        assert_eq!(
            read_config(&dir).protected.dirs,
            vec![PathBuf::from(r"D:\A"), PathBuf::from(r"E:\B")]
        );

        save_protected_at(&dir, &HashSet::new());
        assert!(
            std::fs::read_to_string(config_path_in(&dir))
                .unwrap()
                .contains("dirs = []")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hash_and_quote_in_paths_are_kept() {
        let dir = scratch("weird");
        let weird = r"D:\A #1\it's";
        write_config_in(&dir, &cfg_with(ThemePref::Auto, false, &[weird])).unwrap();
        assert_eq!(read_config(&dir).protected.dirs, vec![PathBuf::from(weird)]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod migrate_tests {
    use super::migrate_into;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};

    static N: AtomicUsize = AtomicUsize::new(0);

    /// 每个用例一个独立空目录，避免互相看见。
    fn scratch(tag: &str) -> PathBuf {
        let n = N.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("solishadow-mig-{}-{}-{n}", std::process::id(), tag));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("建临时目录");
        dir
    }

    fn plant(base: &Path, name: &str) {
        let dir = base.join(name);
        std::fs::create_dir_all(&dir).expect("建旧目录");
        std::fs::write(dir.join("config.toml"), b"lang = \"en\"\n").expect("写配置");
        std::fs::write(dir.join("ops.log"), b"old\n").expect("写日志");
    }

    #[test]
    fn moves_solune_wholesale() {
        let base = scratch("solune");
        plant(&base, "solune");
        assert!(migrate_into(&base));
        assert!(!base.join("solune").exists(), "旧目录应被搬走");
        assert!(base.join("solishadow").join("config.toml").exists());
        assert!(base.join("solishadow").join("ops.log").exists(), "缓存也要跟着走");
    }

    #[test]
    fn falls_back_to_dupfind() {
        let base = scratch("dupfind");
        plant(&base, "dupfind");
        assert!(migrate_into(&base));
        assert!(base.join("solishadow").join("config.toml").exists());
        assert!(!base.join("dupfind").exists());
    }

    #[test]
    fn prefers_newer_name_when_both_exist() {
        let base = scratch("both");
        plant(&base, "solune");
        plant(&base, "dupfind");
        assert!(migrate_into(&base));
        assert!(!base.join("solune").exists(), "应优先搬 solune");
        assert!(base.join("dupfind").exists(), "dupfind 不该被动");
        // 搬过来的是 solune 那份
        let conf = std::fs::read_to_string(base.join("solishadow").join("config.toml")).unwrap();
        assert!(conf.contains("lang"));
    }

    #[test]
    fn merges_into_existing_target_without_overwriting() {
        let base = scratch("exists");
        plant(&base, "solune");
        let new = base.join("solishadow");
        std::fs::create_dir_all(&new).unwrap();
        // 新目录里已经有自己的一份缩略图，旧目录里的配置还是该搬过来
        std::fs::write(new.join("thumbs.jpg"), b"new").unwrap();
        std::fs::write(new.join("config.toml"), b"lang = \"zh\"\n").unwrap();
        assert!(migrate_into(&base));
        // 已有的 config.toml 不被旧值覆盖
        let conf = std::fs::read_to_string(new.join("config.toml")).unwrap();
        assert!(conf.contains("zh"), "新配置不许被旧配置覆盖");
        // 缺的项要补上
        assert!(new.join("ops.log").exists(), "旧日志应补进来");
        assert!(new.join("thumbs.jpg").exists());
    }

    #[test]
    fn replaces_empty_placeholder() {
        let base = scratch("placeholder");
        plant(&base, "solune");
        let new = base.join("solishadow");
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(new.join("config.toml"), b"").unwrap();
        assert!(migrate_into(&base));
        let conf = std::fs::read_to_string(new.join("config.toml")).unwrap();
        assert!(conf.contains("lang"), "0 字节占位应被旧配置替换");
    }

    #[test]
    fn does_nothing_when_no_legacy() {
        let base = scratch("empty");
        assert!(!migrate_into(&base));
        assert!(!base.join("solishadow").exists());
    }
}