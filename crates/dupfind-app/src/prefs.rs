//! 用户偏好：主题（深/浅）与界面语言（中/英）。
//!
//! 存成一个两行的文本文件，不引 serde —— 偏好只有两个字段，
//! 为一个 `key=value` 解析去拉一整套序列化依赖不值当。
//!
//! 读的时候用全局原子量：`tokens()` 和 `i18n::t()` 在整棵渲染树里被调用几十次，
//! 每次沿 `Context` 往下传偏好会把每个签名都污染一遍。

use std::sync::atomic::{AtomicBool, Ordering};

static DARK: AtomicBool = AtomicBool::new(true);
static EN: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Prefs {
    pub dark: bool,
    pub en: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self { dark: true, en: false }
    }
}

impl Prefs {
    /// 把偏好装进全局，并落盘。渲染下一帧就是新主题/新语言。
    pub fn apply(self) {
        DARK.store(self.dark, Ordering::Relaxed);
        EN.store(self.en, Ordering::Relaxed);
        self.save();
    }

    pub fn load(self) -> Self {
        let Ok(s) = std::fs::read_to_string(path()) else {
            return self;
        };
        let mut me = self;
        for line in s.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let on = v.trim() == "1" || v.trim().eq_ignore_ascii_case("true");
            match k.trim() {
                "dark" => me.dark = on,
                "en" => me.en = on,
                _ => {}
            }
        }
        me.apply();
        me
    }

    pub fn save(self) {
        let p = path();
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let body = format!(
            "dark={}\nen={}\n",
            if self.dark { 1 } else { 0 },
            if self.en { 1 } else { 0 }
        );
        let _ = std::fs::write(p, body);
    }

    /// 启动时读：文件不存在就用默认值（深色 + 中文，与定稿原型一致）。
    pub fn boot() -> Self {
        let me = Self::default().load();
        me
    }
}

pub fn dark() -> bool {
    DARK.load(Ordering::Relaxed)
}

pub fn en() -> bool {
    EN.load(Ordering::Relaxed)
}

fn path() -> std::path::PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("dupfind").join("prefs.txt")
}
