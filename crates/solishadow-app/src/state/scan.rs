//! 扫描控制与收尾：起停、暂停、继续，以及 `Done` / `Stopped` 之后的落定。
use std::time::Instant;

use solishadow_core::{Confirm, ScanReport, ScanStats};
use gpui_kit::*;

use super::*;
use crate::i18n::t as tr;
use crate::i18n::tf;
use crate::services::config::ScanOptions;
use crate::services::scan::ScanJob;

impl AppState {
    pub(crate) fn finish(&mut self, report: ScanReport, stopped: bool, cx: &mut Context<Self>) {
        let stopped_at = self.stage;
        self.stats = report.stats;
        self.devices = report.devices;
        self.groups = report.groups.iter().map(GroupRow::from_core).collect();
        // 结果表被整体换成了最终名单，下标表要跟着重建。
        self.reindex();
        self.resort();
        self.selected = 0;
        self.focus_file = 0;
        self.results.show_all_files = false;
        // 状态机落定：完成 / 已中止；`scanning` / `stage` / `ever_scanned` 是它的投影。
        self.set_phase(if stopped { Phase::Aborted } else { Phase::Done });
        self.stopping = false;
        self.paused = false;
        if let Some(job) = &self.job {
            // 内核在文件粒度上原地等暂停，收尾时必须解除，否则线程永远醒不过来。
            job.set_paused(false);
        }
        // 扫描结束后如果还要跑相似图，任务句柄必须留着：后面还有 Similar* 消息。
        if stopped || !self.sim.pending {
            self.sim.pending = false;
            self.job = None;
        }
        self.overrides.clear();
        self.history.clear();
        self.redo.clear();
        self.recompute_keep();
        self.scan_elapsed = self.scan_started.take().map(|t| t.elapsed());
        self.last_sample = None;
        self.ever_scanned = true;
        let read = self.stats.prefix_bytes + self.stats.full_bytes;
        if stopped {
            self.abort = Some(AbortInfo {
                stage: stopped_at,
                groups: self.groups.len(),
                read,
                total: self.stats.bytes_total,
            });
            self.banner = Some(if self.groups.is_empty() {
                tr("已中止 · 还没有结果").to_string()
            } else {
                tf("已中止 · 只确认了 {} 组", &[&self.groups.len()])
            });
        } else {
            self.abort = None;
            self.banner = if self.groups.is_empty() {
                Some(tr("扫描完成，没有找到重复文件").to_string())
            } else {
                None
            };
        }
        self.clamp_selection();
        if self.page == Page::Progress {
            self.page = Page::Results;
        }
        // 「像素更高」开着时，新结果里的图片尺寸要补读一遍再重算一次。
        if self.rules.pixels {
            self.ensure_dims(cx);
        }
        cx.notify();
    }

    pub fn start_scan(&mut self, cx: &mut Context<Self>) {
        if self.roots.is_empty() || self.phase.is_active() {
            return;
        }
        // 慢盘自动降级（原型「慢盘自动降级并提示」）：按上一轮字节量估时，
        // 预计全量读取超过 30 分钟就把本轮确认级别降到采样，并在提示条说明。
        if self.slow_auto && self.confirm != Confirm::Sample && self.ever_scanned {
            let total = self
                .stats
                .prefix_bytes
                .saturating_add(self.stats.full_bytes);
            let slow = self.media_plans().iter().any(|p| p.media.is_slow());
            if slow && total as f64 / 32.0e6 > 1800.0 {
                self.confirm = Confirm::Sample;
                self.banner =
                    Some(tr("检测到慢盘：预计全量读取超过 30 分钟，本轮已改用采样确认。").to_string());
            }
        }
        let cfg = ScanOptions {
            min_size: self.min_size,
            confirm: self.confirm,
            prefix_len: self.prefix_len,
            images_only: self.images_only,
            // 相似图要用"全部图片"，所以只有开了这个开关才在枚举阶段留一份清单。
            collect_images: self.similar,
            use_mft: self.use_mft,
            // 索引就挂在固定路径上：删完再扫不必重算没动过的文件。
            use_index: self.use_index,
        }
        .to_config(&self.index_stat.path);
        let roots = self.roots.clone();

        self.groups.clear();
        self.gidx.clear();
        self.keep_dirty = false;
        self.feed.clear();
        self.feed_counts = FeedTally::default();
        // 新的一轮：流水回到"跟随末行"，从第一行开始跟。
        self.progress.feed_follow = true;
        self.progress.feed_pin = true;
        self.errors.clear();
        self.overrides.clear();
        self.keep.clear();
        self.history.clear();
        self.redo.clear();
        self.stats = ScanStats::default();
        self.devices.clear();
        self.banner = None;
        self.executed = None;
        self.abort = None;
        self.results.show_gates = false;
        self.stage_done = [0; 4];
        self.stage_total = [0; 4];
        self.stage_bytes = [0; 4];
        self.rate_bps = 0.;
        self.rate_history.clear();
        self.last_sample = None;
        self.set_phase(Phase::Enumerating);
        self.stopping = false;
        self.paused = false;
        self.stage_detail = String::new();
        self.sim.groups.clear();
        self.sim.images.clear();
        self.sim.running = false;
        self.sim.pending = self.similar;
        self.sim.done_n = 0;
        self.sim.total = 0;
        self.sim.scanned = 0;
        self.sim.failed = 0;
        self.sim.ever_run = false;
        self.scan_snapshot = Some(self.snapshot());
        self.scan_started = Some(Instant::now());
        self.scan_elapsed = None;
        self.selected = 0;
        self.focus_file = 0;
        self.page = Page::Progress;

        // 线程、通道与暂停 / 取消令牌一起交给 ScanJob：收尾时它自己把索引落盘，
        // 需要相似图比对也由它在同一条通道上接着发消息。
        self.job = Some(ScanJob::scan(roots, cfg));

        cx.notify();
    }

    pub fn stop_scan(&mut self, cx: &mut Context<Self>) {
        if !(self.phase.is_active() || self.sim.running) {
            return;
        }
        if self.phase.is_active() {
            self.stopping = true;
        }
        if let Some(job) = &self.job {
            job.cancel();
            // 停的时候必须解除暂停，否则内核永远醒不过来。
            job.set_paused(false);
        }
        self.paused = false;
        cx.notify();
    }

    pub fn toggle_pause(&mut self, cx: &mut Context<Self>) {
        if !(self.phase.is_active() || self.sim.running) {
            return;
        }
        self.paused = !self.paused;
        if let Some(job) = &self.job {
            job.set_paused(self.paused);
        }
        cx.notify();
    }

    /// 中止后"继续扫描"：重新扫同一批位置，已算过的文件走索引不再读盘。
    pub fn continue_scan(&mut self, cx: &mut Context<Self>) {
        self.abort = None;
        self.start_scan(cx);
    }
}
