//! 扫描位置、配置项与主题：都只改"下一轮怎么扫 / 长什么样"。
use std::path::{Path, PathBuf};

use solishadow_core::Confirm;
use gpui_kit::*;

use super::*;

impl AppState {
    // ── 扫描控制 ───────────────────────────────────────────────────────

    pub fn add_root(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if !self.roots.contains(&path) {
            self.roots.push(path);
            self.executed = None;
            cx.notify();
        }
    }

    pub fn remove_root(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx < self.roots.len() {
            self.roots.remove(idx);
            cx.notify();
        }
    }

    /// 当前位置列表的介质计划（带缓存：存储 IOCTL 不该每帧都做）。
    pub fn media_plans(&mut self) -> Vec<solishadow_core::RootPlan> {
        if self.media_plans_for != self.roots {
            self.media_plans = crate::services::config::media_plans(&self.roots);
            self.media_plans_for = self.roots.clone();
        }
        self.media_plans.clone()
    }

    /// 上一轮这个位置的设备统计（还没扫过就是 None）。
    pub fn device_stat(&self, root: &Path) -> Option<&solishadow_core::DeviceStat> {
        self.devices.iter().find(|d| d.root == root)
    }

    pub fn pick_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 关键：不能用 rfd 的同步 API。它会在调用线程里跑 IFileDialog::Show 的模态循环，
        // 而这里就是 GPUI 的事件循环线程——对话框一开，窗口就不再重绘、点不动。
        // AsyncFileDialog 在独立线程上 Show；set_parent 把主窗口设为 owner，
        // 对话框才会压在窗口之上，主窗口按系统模态被禁用。
        let dialog = rfd::AsyncFileDialog::new()
            .set_parent(&*window)
            .pick_folder();
        cx.spawn(async move |this, cx| {
            let Some(file) = dialog.await else { return };
            let path = file.path().to_path_buf();
            let _ = this.update(cx, |state, cx| state.add_root(path, cx));
        })
        .detach();
    }

    // ── 配置与过期 ─────────────────────────────────────────────────────

    pub fn snapshot(&self) -> ScanSnapshot {
        ScanSnapshot {
            min_size: self.min_size,
            confirm: self.confirm,
            images_only: self.images_only,
        }
    }

    /// 结果是否基于"当前配置"。只有影响结果集的改动才算过期。
    pub fn is_stale(&self) -> bool {
        !self.groups.is_empty() && self.scan_snapshot != Some(self.snapshot())
    }

    pub fn set_min_size(&mut self, n: u64, cx: &mut Context<Self>) {
        if self.min_size != n {
            self.min_size = n;
            cx.notify();
        }
    }

    pub fn set_confirm(&mut self, c: Confirm, cx: &mut Context<Self>) {
        if self.confirm != c {
            self.confirm = c;
            cx.notify();
        }
    }

    /// 采样窗口只决定前缀读多少：改它不强制重扫，但采样档的结论会随之变化。
    pub fn set_prefix_len(&mut self, n: usize, cx: &mut Context<Self>) {
        if self.prefix_len != n {
            self.prefix_len = n;
            cx.notify();
        }
    }

    pub fn set_images_only(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.images_only != on {
            self.images_only = on;
            cx.notify();
        }
    }

    /// 索引只影响快慢：切换它不标过期，下次扫描才生效。
    pub fn set_use_index(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.use_index != on {
            self.use_index = on;
            cx.notify();
        }
    }

    /// NTFS 直读同样只影响快慢：拿不到卷句柄就回退，结果集不变。
    pub fn set_use_mft(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.use_mft != on {
            self.use_mft = on;
            cx.notify();
        }
    }

    /// 慢盘自动降级：开扫前按上一轮字节量估时，超过 30 分钟就改用采样确认。
    pub fn set_slow_auto(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.slow_auto != on {
            self.slow_auto = on;
            cx.notify();
        }
    }

    /// 「还原配置」：把三项影响结果集的设置退回到产出当前结果时的那一轮。
    pub fn restore_config(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self.scan_snapshot {
            self.min_size = s.min_size;
            self.confirm = s.confirm;
            self.images_only = s.images_only;
            self.last_action = Some(
                crate::i18n::t("已还原到产出结果时的配置").to_string(),
            );
            cx.notify();
        }
    }

    pub(crate) fn set_theme(
        &mut self,
        theme: crate::prefs::ThemePref,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.prefs.theme = theme;
        self.prefs.apply();
        self.system_dark = !matches!(
            window.appearance(),
            WindowAppearance::Light | WindowAppearance::VibrantLight
        );
        self.apply_theme_mode(cx);
        cx.notify();
    }

    /// 当前主题解析后的深浅（「跟随系统」看 `system_dark`）。
    pub(crate) fn resolved_dark(&self) -> bool {
        match self.prefs.theme {
            crate::prefs::ThemePref::Auto => self.system_dark,
            crate::prefs::ThemePref::Dark => true,
            crate::prefs::ThemePref::Light => false,
        }
    }

    /// 把解析后的深浅同步给组件库主题（按钮、开关等组件的配色跟它走）。
    ///
    /// 两次 `update` 是必须的：赋 `mode` 会重新加载该模式的默认主题、把颜色盖回去，
    /// 所以色板要在模式定下来之后再刷一遍。
    pub(crate) fn apply_theme_mode(&self, cx: &mut Context<Self>) {
        let dark = self.resolved_dark();
        gpui_kit::component::Theme::update(cx, |theme| {
            theme.mode = if dark {
                gpui_kit::component::ThemeMode::Dark
            } else {
                gpui_kit::component::ThemeMode::Light
            };
        });
        gpui_kit::component::Theme::update(cx, |theme| {
            crate::palette::apply(theme, dark);
        });
    }

    pub(crate) fn set_en(&mut self, en: bool, cx: &mut Context<Self>) {
        self.prefs.en = en;
        self.prefs.apply();
        cx.notify();
    }
}
