//! 可见列表、选中态与键盘：结果页"现在指着哪一组、哪一个文件"。
use gpui_kit::*;

use super::*;

impl AppState {
    // ── 可见列表与选择 ─────────────────────────────────────────────────

    pub fn visible_indices(&self) -> Vec<usize> {
        if self.results.tab == ResultTab::Similar {
            // 相似图不是重复组：它有自己的列表与详情，不参与重复判定。
            return Vec::new();
        }
        let needle = self.results.filter.trim().to_lowercase();
        self.groups
            .iter()
            .enumerate()
            .filter(|(_, g)| self.results.tab.matches(g))
            .filter(|(_, g)| {
                if needle.is_empty() {
                    return true;
                }
                g.files.iter().any(|f| {
                    f.name.to_lowercase().contains(&needle)
                        || f.dir.to_lowercase().contains(&needle)
                })
            })
            .map(|(ix, _)| ix)
            .collect()
    }

    /// 相似图列表的可见下标（同样吃搜索词）。
    pub fn sim_visible(&self) -> Vec<usize> {
        let needle = self.results.filter.trim().to_lowercase();
        self.sim
            .groups
            .iter()
            .enumerate()
            .filter(|(_, g)| {
                if needle.is_empty() {
                    return true;
                }
                g.files.iter().any(|f| {
                    f.name.to_lowercase().contains(&needle)
                        || f.dir.to_lowercase().contains(&needle)
                })
            })
            .map(|(ix, _)| ix)
            .collect()
    }

    /// 当前页签下"可上下移动的行数"。
    pub fn active_len(&self) -> usize {
        if self.results.tab == ResultTab::Similar {
            self.sim_visible().len()
        } else {
            self.visible_indices().len()
        }
    }

    /// 当前页签下的组数（不含搜索过滤），用于页签上的数字。
    pub fn count_tab(&self, tab: ResultTab) -> usize {
        match tab {
            ResultTab::Similar => self.sim.groups.len(),
            _ => self.groups.iter().filter(|g| tab.matches(g)).count(),
        }
    }

    pub fn selected_group(&self) -> Option<&GroupRow> {
        let vis = self.visible_indices();
        let ix = *vis.get(self.selected)?;
        self.groups.get(ix)
    }

    pub fn selected_sim_group(&self) -> Option<&SimGroupRow> {
        let vis = self.sim_visible();
        let ix = *vis.get(self.selected)?;
        self.sim.groups.get(ix)
    }

    pub fn clamp_selection(&mut self) {
        let len = self.active_len();
        if len == 0 {
            self.selected = 0;
        } else if self.selected >= len {
            self.selected = len - 1;
        }
        self.results.show_all_files = false;
    }

    pub fn select_pos(&mut self, pos: usize, cx: &mut Context<Self>) {
        let len = self.active_len();
        if len == 0 {
            return;
        }
        self.selected = pos.min(len - 1);
        self.focus_file = 0;
        self.results.show_all_files = false;
        cx.notify();
    }

    /// J / K：在可见组之间前后移动。到头就停住，不绕回。
    pub fn step_group(&mut self, delta: i32, cx: &mut Context<Self>) {
        let len = self.active_len();
        if len == 0 {
            return;
        }
        let next = (self.selected as i32 + delta).clamp(0, len as i32 - 1);
        self.selected = next as usize;
        self.focus_file = 0;
        self.results.show_all_files = false;
        cx.notify();
    }

    /// 1–9：把焦点切到组内第 N 个文件（预览随之切换）。
    pub fn focus_file_at(&mut self, ix: usize, cx: &mut Context<Self>) {
        // 相似图页没有重复组的判定语义，但同样要能逐张浏览。
        if self.results.tab == ResultTab::Similar {
            if let Some(g) = self.selected_sim_group() {
                if ix < g.files.len() {
                    self.focus_file = ix;
                    cx.notify();
                }
            }
            return;
        }
        let Some(g) = self.selected_group() else {
            return;
        };
        if ix < g.files.len() {
            self.focus_file = ix;
            cx.notify();
        }
    }

    /// X：把当前聚焦的文件在"保留 / 删除"之间翻转。
    pub fn toggle_focus_file(&mut self, cx: &mut Context<Self>) {
        let Some(g) = self.selected_group() else {
            return;
        };
        let Some(f) = g.files.get(self.focus_file) else {
            return;
        };
        self.toggle_keep(f.path.clone(), cx);
    }

    /// 全局快捷键。`observe_keystrokes` 把已解析的按键交过来，
    /// 搜索框有焦点时一律让位给输入。
    pub fn handle_key(&mut self, key: &str, ctrl: bool, shift: bool, cx: &mut Context<Self>) {
        if self.results.search_focused {
            return;
        }
        if ctrl && key == "z" {
            if shift {
                self.redo(cx);
            } else {
                self.undo(cx);
            }
            return;
        }
        if ctrl && key == "y" {
            self.redo(cx);
            return;
        }
        if self.page != Page::Results {
            return;
        }
        if self.cmp.current.is_some() {
            match key {
                "escape" => self.close_compare(cx),
                // 对比视图里 J/K 换相邻组：换组后 A/B 回到前两张。
                "j" | "down" | "k" | "up" => {
                    let delta = if matches!(key, "k" | "up") { -1 } else { 1 };
                    self.step_group(delta, cx);
                    let ok = self
                        .selected_group()
                        .map(|g| g.files.len() >= 2)
                        .unwrap_or(false);
                    if ok {
                        let mode = self
                            .cmp
                            .current
                            .map(|c| c.mode)
                            .unwrap_or(CompareMode::Split);
                        self.cmp.current = Some(Compare {
                            a: 0,
                            b: 1,
                            split: 0.5,
                            mode,
                        });
                    } else {
                        self.cmp.current = None;
                    }
                    cx.notify();
                }
                _ => {}
            }
            return;
        }
        match key {
            "j" | "down" => self.step_group(1, cx),
            "k" | "up" => self.step_group(-1, cx),
            "x" | "space" => self.toggle_focus_file(cx),
            "enter" => self.open_compare(cx),
            "escape" => {
                if self.confirm_execute {
                    self.confirm_execute = false;
                    cx.notify();
                }
            }
            "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => {
                if let Ok(n) = key.parse::<usize>() {
                    self.focus_file_at(n - 1, cx);
                }
            }
            _ => {}
        }
    }

    pub fn set_tab(&mut self, tab: ResultTab, cx: &mut Context<Self>) {
        if self.results.tab != tab {
            self.results.tab = tab;
            self.selected = 0;
            self.focus_file = 0;
            // 换页签等于换了一份列表：从顶部看起，别停在上一个页签的滚动位置。
            self.results
                .groups_scroll
                .scroll_to_item(0, ScrollStrategy::Top);
            self.clamp_selection();
            cx.notify();
        }
    }

    pub fn set_filter(&mut self, text: String, cx: &mut Context<Self>) {
        if self.results.filter != text {
            self.results.filter = text;
            self.selected = 0;
            self.focus_file = 0;
            self.results
                .groups_scroll
                .scroll_to_item(0, ScrollStrategy::Top);
            self.clamp_selection();
            cx.notify();
        }
    }
}
