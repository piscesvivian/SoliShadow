//! 手动改判与历史栈：覆盖规则结果，可撤销、可一键恢复规则。
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use gpui_kit::*;

use super::*;
use crate::i18n::t as tr;
use crate::i18n::tf;
use crate::services::scan::ScanJob;

impl AppState {
    pub fn toggle_rule(&mut self, rule: KeepRule, cx: &mut Context<Self>) {
        self.rules.toggle(rule);
        self.recompute_keep();
        self.last_action = Some(tf("规则「{}」已切换", &[&tr(rule.label())]));
        // 「像素更高」需要图片尺寸：规则刚打开时后台补读一遍，读完自动重算。
        if rule == KeepRule::Pixels && self.rules.pixels {
            self.ensure_dims(cx);
        }
        cx.notify();
    }

    /// 读图片尺寸：只读文件头，不解码像素。规则④与预览都靠它。
    ///
    /// 放到后台线程，因为几万张图逐个开文件也要几百毫秒，卡在 UI 线程就是一帧卡顿。
    pub fn ensure_dims(&mut self, cx: &mut Context<Self>) {
        if self.dims_loading || !self.rules.pixels || self.groups.is_empty() {
            return;
        }
        let mut seen: HashSet<PathBuf> = HashSet::new();
        let mut need: Vec<PathBuf> = Vec::new();
        for g in &self.groups {
            for f in &g.files {
                if f.is_image() && !self.dims.contains_key(&f.path) && seen.insert(f.path.clone()) {
                    need.push(f.path.clone());
                }
            }
        }
        if need.is_empty() {
            return;
        }
        // 读尺寸是旁挂任务：没有扫描在跑时，借一个纯通道发回结果。
        if self.job.is_none() {
            self.job = Some(ScanJob::channel());
        }
        let Some(tx) = self.job.as_ref().map(|job| job.sender()) else {
            return;
        };
        self.dims_loading = true;
        std::thread::spawn(move || {
            let out: Vec<(PathBuf, Option<(u32, u32)>)> = need
                .into_iter()
                .map(|p| {
                    let wh = crate::thumbs::dimensions(&p);
                    (p, wh)
                })
                .collect();
            let _ = tx.send(Msg::Dims(out));
        });
        cx.notify();
    }

    /// 只补读当前预览这一张的尺寸。
    ///
    /// `ensure_dims` 是规则④的批量任务，没开「像素更高」时不会跑；预览之前
    /// 直接查 `dims`，所以分辨率永远是 "—"。这里不依赖规则开关，单张读文件头。
    pub fn ensure_dims_for(&mut self, path: &Path, cx: &mut Context<Self>) {
        if self.dims_loading || self.dims.contains_key(path) {
            return;
        }
        if self.job.is_none() {
            self.job = Some(ScanJob::channel());
        }
        let Some(tx) = self.job.as_ref().map(|job| job.sender()) else {
            return;
        };
        self.dims_loading = true;
        let path = path.to_path_buf();
        std::thread::spawn(move || {
            let wh = crate::thumbs::dimensions(&path);
            let _ = tx.send(Msg::Dims(vec![(path, wh)]));
        });
        cx.notify();
    }

    fn record(&mut self, label: impl Into<String>, changes: Vec<Change>) {
        if changes.is_empty() {
            return;
        }
        let label = label.into();
        self.last_action = Some(tf("{} · {} 处 · 可撤销", &[&label, &changes.len()]));
        // 新的改判会分叉，旧的重做路径作废。
        self.redo.clear();
        if self.history.len() >= 40 {
            self.history.remove(0);
        }
        self.history.push(Step { label, changes });
    }

    /// 写入一组覆盖值（同时记录差量）。已经被保护区否决的路径跳过。
    fn apply_overrides(&mut self, label: impl Into<String>, changes: Vec<(PathBuf, bool)>) {
        let mut diffs = Vec::new();
        for (path, value) in changes {
            if dir_protected(&path, &self.protected) && !value {
                continue;
            }
            let old = self.overrides.get(&path).copied();
            if old == Some(value) {
                continue;
            }
            diffs.push(Change {
                path: path.clone(),
                before: old,
                after: Some(value),
            });
            self.overrides.insert(path, value);
        }
        self.recompute_keep();
        self.record(label, diffs);
    }

    /// 组内至少留一份：返回该组当前保留数。
    fn kept_in_group(&self, group_ix: usize) -> usize {
        self.groups
            .get(group_ix)
            .map(|g| g.files.iter().filter(|f| self.is_kept(&f.path)).count())
            .unwrap_or(0)
    }

    pub fn toggle_keep(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let was = self.is_kept(&path);
        if was {
            if self.is_protected(&path) {
                self.banner = Some(tr("保护区的文件不会被删除").to_string());
                cx.notify();
                return;
            }
            // 组内只剩这一份就不许再删：结构性保护，杜绝整组删空。
            if let Some(ix) = self.group_of(&path) {
                if self.kept_in_group(ix) <= 1 {
                    self.banner = Some(tr("每组至少保留一份").to_string());
                    cx.notify();
                    return;
                }
            }
        }
        self.apply_overrides(
            tr(if was { "改为删除" } else { "改为保留" }),
            vec![(path, !was)],
        );
        cx.notify();
    }

    pub fn group_of(&self, path: &std::path::Path) -> Option<usize> {
        self.groups
            .iter()
            .position(|g| g.files.iter().any(|f| f.path.as_path() == path))
    }

    /// 组内只留规则链选出的那份（"保留最短名"按钮背后的动作）。
    pub fn keep_best(&mut self, pos: usize, cx: &mut Context<Self>) {
        let Some(group_ix) = self.visible_indices().get(pos).copied() else {
            return;
        };
        let Some(g) = self.groups.get(group_ix) else {
            return;
        };
        // 卡头按钮是「保留最旧名」：直接按 mtime 取最早的一份，
        // 不再套用五条规则（否则按钮文案和结果会对不上）。
        let best = g
            .files
            .iter()
            .enumerate()
            .min_by_key(|(_, f)| f.mtime)
            .map(|(ix, _)| ix)
            .unwrap_or(0);
        let changes = g
            .files
            .iter()
            .enumerate()
            .map(|(ix, f)| (f.path.clone(), ix == best))
            .collect();
        self.apply_overrides(tr("只保留最旧的一份"), changes);
        cx.notify();
    }

    /// 全部保留 —— 覆盖式操作，天然可撤销。
    pub fn keep_all(&mut self, cx: &mut Context<Self>) {
        let changes: Vec<(PathBuf, bool)> = self
            .groups
            .iter()
            .flat_map(|g| g.files.iter())
            .filter(|f| !self.is_kept(&f.path))
            .map(|f| (f.path.clone(), true))
            .collect();
        self.apply_overrides(tr("全部保留"), changes);
        cx.notify();
    }

    /// 回到规则判定：清空所有手动覆盖，按当前规则链重算。
    pub fn restore_rules(&mut self, cx: &mut Context<Self>) {
        let mut changes: Vec<Change> = self
            .overrides
            .iter()
            .map(|(p, v)| Change {
                path: p.clone(),
                before: Some(*v),
                after: None,
            })
            .collect();
        changes.sort_by(|a, b| a.path.cmp(&b.path));
        self.overrides.clear();
        self.recompute_keep();
        self.record(tr("恢复规则结果"), changes);
        cx.notify();
    }

    pub fn undo(&mut self, cx: &mut Context<Self>) {
        if let Some(step) = self.history.pop() {
            let n = step.changes.len();
            for c in step.changes.iter().rev() {
                match c.before {
                    Some(v) => {
                        self.overrides.insert(c.path.clone(), v);
                    }
                    None => {
                        self.overrides.remove(&c.path);
                    }
                }
            }
            self.recompute_keep();
            self.redo.push(step);
            self.last_action = Some(tf("已撤销上一步 · {} 处", &[&n]));
            cx.notify();
        }
    }

    pub fn redo(&mut self, cx: &mut Context<Self>) {
        if let Some(step) = self.redo.pop() {
            let n = step.changes.len();
            for c in step.changes.iter() {
                match c.after {
                    Some(v) => {
                        self.overrides.insert(c.path.clone(), v);
                    }
                    None => {
                        self.overrides.remove(&c.path);
                    }
                }
            }
            self.recompute_keep();
            self.history.push(step);
            self.last_action = Some(tf("已重做 · {} 处", &[&n]));
            cx.notify();
        }
    }
}
