//! 删除、还原与右键菜单：执行之后判定历史冻结，回退交给回收站。
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use gpui_kit::*;

use super::util::csv_field;
use super::*;
use crate::i18n::t as tr;
use crate::i18n::tf;
use crate::services::delete::DeleteService;

impl AppState {
    /// 右键菜单的开关。位置是窗口坐标，菜单挂在窗口根层，不随三栏滚动跑偏。
    pub fn open_ctx_menu(&mut self, path: PathBuf, x: f32, y: f32, cx: &mut Context<Self>) {
        self.ctx_menu = Some((x, y, path));
        cx.notify();
    }

    pub fn close_ctx_menu(&mut self, cx: &mut Context<Self>) {
        if self.ctx_menu.take().is_some() {
            cx.notify();
        }
    }

    /// 在资源管理器里定位并选中这个文件。
    pub fn reveal(&mut self, path: &Path, cx: &mut Context<Self>) {
        crate::services::reveal::reveal(path);
        self.last_action = Some(tr("已在资源管理器中定位").to_string());
        cx.notify();
    }

    pub fn protect_dir(&mut self, dir: PathBuf, cx: &mut Context<Self>) {
        if !self.protected.remove(&dir) {
            self.protected.insert(dir);
        }
        crate::prefs::save_protected(&self.protected);
        self.recompute_keep();
        cx.notify();
    }

    pub fn delete_paths(&self) -> Vec<PathBuf> {
        self.groups
            .iter()
            .flat_map(|g| g.files.iter())
            .filter(|f| !self.is_kept(&f.path) && !self.is_protected(&f.path))
            .map(|f| f.path.clone())
            .collect()
    }

    pub fn pending_bytes(&self) -> u64 {
        self.groups
            .iter()
            .flat_map(|g| g.files.iter())
            .filter(|f| !self.is_kept(&f.path) && !self.is_protected(&f.path))
            .map(|f| f.size)
            .sum()
    }

    /// 执行删除：只走回收站，记录操作，然后冻结判定历史。
    pub fn execute(&mut self, cx: &mut Context<Self>) {
        // 过期结果禁止执行：采样确认标出来的"重复"在全量确认下可能根本不重复。
        if self.is_stale() {
            self.banner = Some(tr("配置已改，结果已过期；请先重新扫描").to_string());
            cx.notify();
            return;
        }
        let paths = self.delete_paths();
        if paths.is_empty() {
            self.banner = Some(tr("没有需要删除的文件").to_string());
            cx.notify();
            return;
        }
        let bytes = self.pending_bytes();
        match DeleteService::execute(&paths, bytes) {
            Ok(rec) => {
                self.last_deleted = Some(rec);
                self.executed = Some(tf("已把 {} 个文件移入回收站", &[&paths.len()]));
                self.banner = Some(tf(
                    "已把 {} 个文件移入回收站，可释放 {} · 可撤销",
                    &[&paths.len(), &human(bytes)],
                ));
                // 文件已进回收站：从结果里移除，丢掉不足两份的组，冻结判定历史。
                let gone: HashSet<PathBuf> = paths.into_iter().collect();
                for g in self.groups.iter_mut() {
                    g.files.retain(|f| !gone.contains(&f.path));
                }
                self.groups.retain(|g| g.files.len() >= 2);
                // 组数量变了，下标表要重建（否则流式更新会写到错的行上）。
                self.reindex();
                self.overrides.retain(|p, _| !gone.contains(p));
                self.keep.retain(|p| !gone.contains(p));
                self.history.clear();
                self.redo.clear();
                self.recompute_keep();
                self.clamp_selection();
                self.last_action = Some(tr("删除后判定历史已冻结；回退请用「撤销删除」").to_string());
            }
            Err(err) => {
                self.banner = Some(tf("删除失败：{}", &[&err]));
            }
        }
        cx.notify();
    }

    /// 执行后的撤销：按记录里的回收站条目还原。
    pub fn undo_delete(&mut self, cx: &mut Context<Self>) {
        let Some(rec) = self.last_deleted.take() else {
            self.banner = Some(tr("没有可撤销的删除").to_string());
            cx.notify();
            return;
        };
        match DeleteService::restore(&rec) {
            Ok(n) => {
                self.banner = Some(tf("已从回收站还原 {} 个文件；重新扫描可看到它们", &[&n]));
                self.last_action = Some(tf("已还原 {} 个文件", &[&n]));
            }
            Err(e) => {
                self.last_deleted = Some(rec);
                self.banner = Some(e);
            }
        }
        cx.notify();
    }

    /// 跨启动还原：上一轮进程删掉的那批文件，靠 ops.log 在这里找回来。
    ///
    /// `last_deleted` 是内存态，重启就没了；ops.log 才是能跨进程兑现的那条记录。
    pub fn restore_last_op(&mut self, cx: &mut Context<Self>) {
        let Some(rec) = crate::ops::last() else {
            self.banner = Some(tr("没有可还原的删除记录").to_string());
            cx.notify();
            return;
        };
        match DeleteService::restore(&rec) {
            Ok(n) => {
                self.last_deleted = None;
                self.banner = Some(tf("已从回收站还原 {} 个文件；重新扫描可看到它们", &[&n]));
                self.last_action = Some(tf("已还原 {} 个文件", &[&n]));
            }
            Err(e) => self.banner = Some(e),
        }
        cx.notify();
    }

    /// 导出结果 CSV（诊断条与缓存页共用）。
    pub fn export_csv(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 同上：保存对话框也必须离开 UI 线程，否则整个窗口在选路径期间是冻住的。
        let dialog = rfd::AsyncFileDialog::new()
            .set_parent(&*window)
            .set_file_name("solishadow-report.csv")
            .add_filter("CSV", &["csv"])
            .save_file();
        cx.spawn(async move |this, cx| {
            let Some(file) = dialog.await else { return };
            let path = file.path().to_path_buf();
            let _ = this.update(cx, |state, cx| {
                match state.write_csv(&path) {
                    Ok(n) => {
                        state.banner = Some(tf("已导出 {} 行：{}", &[&n, &path.display()]));
                    }
                    Err(e) => state.banner = Some(tf("导出失败：{}", &[&e])),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn write_csv(&self, path: &Path) -> std::io::Result<usize> {
        use std::io::Write;
        let mut out = std::io::BufWriter::new(std::fs::File::create(path)?);
        writeln!(out, "group_id,path,size,mtime,blake3,decision")?;
        let mut rows = 0usize;
        for (gi, g) in self.groups.iter().enumerate() {
            let hash = g.hash_hex();
            for f in &g.files {
                let mtime = f
                    .mtime
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_secs().to_string())
                    .unwrap_or_default();
                let decision = if self.is_protected(&f.path) {
                    "protected"
                } else if self.is_kept(&f.path) {
                    "keep"
                } else {
                    "delete"
                };
                writeln!(
                    out,
                    "g{},{},{},{},{},{}",
                    gi + 1,
                    csv_field(&f.path.to_string_lossy()),
                    f.size,
                    mtime,
                    hash,
                    decision
                )?;
                rows += 1;
            }
        }
        out.flush()?;
        Ok(rows)
    }
}
