//! 对比视图、缩略图、索引清理、排序与进度数字：结果页的展示侧工具。
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use gpui_kit::*;

use super::judge::group_oldest;
use super::*;
use crate::i18n::t as tr;
use crate::i18n::tf;

impl AppState {
    // ── 对比视图 ───────────────────────────────────────────────────────

    /// 打开对比视图。组内不足两张就什么都不做。
    pub fn open_compare(&mut self, cx: &mut Context<Self>) {
        let ok = self
            .selected_group()
            .map(|g| g.files.len() >= 2)
            .unwrap_or(false);
        if !ok {
            return;
        }
        self.cmp.current = Some(Compare {
            a: 0,
            b: 1,
            split: 0.5,
            mode: CompareMode::Split,
        });
        cx.notify();
    }

    pub fn close_compare(&mut self, cx: &mut Context<Self>) {
        self.cmp.current = None;
        cx.notify();
    }

    pub fn set_compare_mode(&mut self, mode: CompareMode, cx: &mut Context<Self>) {
        if let Some(c) = self.cmp.current.as_mut() {
            c.mode = mode;
            cx.notify();
        }
    }

    /// 拖动分割线。夹到 0–100%：原型允许把分割线拖到最边上，
    /// 让用户整幅看清 A 或 B（不是只留 2% 的残片）。
    pub fn set_compare_split(&mut self, f: f32, cx: &mut Context<Self>) {
        if let Some(c) = self.cmp.current.as_mut() {
            c.split = f.clamp(0.0, 1.0);
            cx.notify();
        }
    }

    /// 底部缩略图条里点某张：`as_a` 决定改写 A 还是 B。
    pub fn set_compare_side(&mut self, as_a: bool, ix: usize, cx: &mut Context<Self>) {
        if let Some(c) = self.cmp.current.as_mut() {
            if as_a {
                c.a = ix;
            } else {
                c.b = ix;
            }
            cx.notify();
        }
    }

    // ── 缩略图 ─────────────────────────────────────────────────────────

    /// 保证这张图有缩略图可用。没有就排一个后台任务，UI 先画占位。
    ///
    /// 关键点：`cx.background_executor()` 里只做解码 + 写盘，不碰实体；
    /// 生成完了再 `update` 回 UI 线程插表并 `notify`。
    pub fn ensure_thumb(
        &mut self,
        path: &Path,
        size: u64,
        mtime: Option<SystemTime>,
        cx: &mut Context<Self>,
    ) {
        if self.thumbs.contains_key(path) {
            return;
        }
        if !self.thumbs_pending.claim(path) {
            return;
        }
        let src = path.to_path_buf();
        cx.spawn(async move |this, cx| {
            let p = src.clone();
            let out = cx
                .background_executor()
                .spawn(async move { crate::thumbs::ensure(&p, size, mtime) })
                .await;
            let src2 = src.clone();
            let _ = this.update(cx, |state, cx| {
                state.thumbs_pending.release(&src2);
                state.thumbs.insert(src2, out);
                cx.notify();
            });
        })
        .detach();
    }

    /// 渲染时取图：有缩略图就用缩略图，没有就先给原图（GPUI 会异步解码），
    /// 同时把缩略图排进后台队列。
    pub fn image_for(&self, path: &Path) -> PathBuf {
        self.thumbs
            .get(path)
            .cloned()
            .unwrap_or_else(|| path.to_path_buf())
    }

    /// 清空缩略图缓存目录。
    pub fn clear_thumbs(&mut self, cx: &mut Context<Self>) {
        match crate::thumbs::clear() {
            Ok(n) => {
                self.thumbs.clear();
                self.thumbs_pending = Default::default();
                self.last_action = Some(tf("已清 {} 张缩略图", &[&n]));
            }
            Err(e) => self.banner = Some(tf("清空缩略图失败：{}", &[&e])),
        }
        cx.notify();
    }

    /// 清空索引缓存（磁盘上的也删掉）。下次扫描会重新算一遍。
    ///
    /// 页面上留一句结果提示：这一步不可逆（索引没了只能重算），
    /// 只让「已索引 0」发生变化、别处仍挂着旧数字，用户会以为没生效。
    pub fn clear_index(&mut self, cx: &mut Context<Self>) {
        let dropped = self.index_stat.entries;
        match crate::services::index::clear(&self.index_stat.path) {
            Ok(()) => {
                self.index_stat.entries = 0;
                self.index_stat.bytes = 0;
                self.banner = Some(tf(
                    "已清空 {} 条索引条目 · 原文件不受影响",
                    &[&dropped],
                ));
            }
            Err(e) => {
                self.banner = Some(tf("清空索引失败：{}", &[&e]));
            }
        }
        cx.notify();
    }

    /// 重建索引 = 清空后冷扫一次；入口放在缓存页。
    pub fn rebuild_index(&mut self, cx: &mut Context<Self>) {
        self.clear_index(cx);
        if self.roots.is_empty() {
            self.banner = Some(tr("先添加扫描位置，再重建索引").to_string());
        } else {
            self.start_scan(cx);
        }
        cx.notify();
    }

    // ── 排序 ───────────────────────────────────────────────────────────

    /// 切换排序口径。排序不碰判定，只改顺序，所以不需要写历史栈。
    pub fn set_sort(&mut self, key: SortKey, cx: &mut Context<Self>) {
        if self.results.sort == key {
            return;
        }
        self.results.sort = key;
        self.resort();
        self.selected = 0;
        self.focus_file = 0;
        self.results
            .groups_scroll
            .scroll_to_item(0, gpui_kit::ScrollStrategy::Top);
        cx.notify();
    }

    pub fn resort(&mut self) {
        match self.results.sort {
            SortKey::Wasted => self.groups.sort_by_key(|g| std::cmp::Reverse(g.wasted())),
            SortKey::Copies => self.groups.sort_by(|a, b| {
                b.files
                    .len()
                    .cmp(&a.files.len())
                    .then_with(|| b.wasted().cmp(&a.wasted()))
            }),
            SortKey::Created => {
                self.groups.sort_by(|a, b| {
                    let (ka, kb) = (group_oldest(a), group_oldest(b));
                    // 没有时间戳的组统一沉底，不参与"最早"的比较。
                    ka.is_none().cmp(&kb.is_none()).then_with(|| ka.cmp(&kb))
                });
            }
        }
        // 顺序变了，下标表跟着重建。
        self.reindex();
    }

    // ── 进度数字 ───────────────────────────────────────────────────────

    /// 某一段的完成比例（0..1）。分母未知时退化为 0。
    pub fn stage_fraction(&self, ix: usize) -> f32 {
        let total = self.stage_total[ix];
        if total == 0 {
            return 0.;
        }
        (self.stage_done[ix] as f32 / total as f32).clamp(0., 1.)
    }

    /// 总进度：四段按权重 5 / 35 / 45 / 10 拼起来。
    pub fn scan_percent(&self) -> f32 {
        let weights = [0.05f32, 0.35, 0.45, 0.10];
        let Some(cur) = self.stage else {
            return if self.scanning { 0. } else { 1. };
        };
        let cur = stage_index(cur);
        let mut p = 0f32;
        for (ix, w) in weights.iter().enumerate() {
            if ix < cur {
                p += w;
            } else if ix == cur {
                p += w * self.stage_fraction(ix);
            }
        }
        p.clamp(0., 1.)
    }

    pub fn scan_read_bytes(&self) -> u64 {
        self.stage_bytes.iter().sum()
    }

    pub fn eta(&self) -> Option<Duration> {
        let p = self.scan_percent();
        let elapsed = self.scan_started?.elapsed();
        if p <= 0.02 || elapsed.as_secs_f32() < 0.5 {
            return None;
        }
        let total = elapsed.as_secs_f64() / p as f64;
        Some(Duration::from_secs_f64(
            (total - elapsed.as_secs_f64()).max(0.),
        ))
    }

    pub fn elapsed(&self) -> Option<Duration> {
        self.scan_started.map(|t| t.elapsed()).or(self.scan_elapsed)
    }
}
