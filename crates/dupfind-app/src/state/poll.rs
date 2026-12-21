//! 每 80ms 一次的轮询：把后台线程攒下的消息搬进状态。
use std::time::Instant;

use dupfind_core::{FileKind, Stage};
use gpui_kit::*;

use super::*;

impl AppState {
    pub(crate) fn start_polling(&mut self, cx: &mut Context<Self>) {
        self._poll = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(80))
                    .await;
                let alive = this
                    .update(cx, |state, cx| {
                        state.tick(cx);
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        }));
    }

    /// 每 80 ms 一次：先把搜索框的真实文本同步进状态，再搬后台消息。
    ///
    /// 搜索框的 Change 事件在本机实测不保证能触发父视图重绘，
    /// 80 ms 轮询既保证"输入即筛选"，也不会让 UI 空转（读一次字符串而已）。
    fn tick(&mut self, cx: &mut Context<Self>) {
        if let Some(input) = &self.results.search {
            let live = input.read(cx).value().to_string();
            if live != self.results.filter {
                self.results.filter = live;
                self.selected = 0;
                self.focus_file = 0;
                self.clamp_selection();
                cx.notify();
            }
        }
        self.drain(cx);
    }

    fn drain(&mut self, cx: &mut Context<Self>) {
        // 先把消息搬到一个临时 Vec 再处理：不然读通道的不可变借用会和 `apply` 的
        // `&mut self` 撞车。顺手也把"处理消息"和"读 channel"分开，日志更干净。
        let mut batch = Vec::new();
        if let Some(rx) = self.job.as_ref().and_then(|job| job.rx()) {
            // 一次最多搬 4000 条：扫描百万文件时不能让一帧卡在搬数据上。
            for _ in 0..4000 {
                match rx.try_recv() {
                    Ok(msg) => batch.push(msg),
                    Err(_) => break,
                }
            }
        }
        if batch.is_empty() {
            return;
        }
        for msg in batch {
            self.apply(msg, cx);
        }
        // 一批消息处理完只重算一次保留项：前缀阶段结束会一次灌进几千个组，
        // 逐条重算会在 UI 线程上白算几百万次路径比较，进度条就"卡住"了。
        if self.keep_dirty {
            self.keep_dirty = false;
            self.recompute_keep();
        }
        cx.notify();
    }

    fn apply(&mut self, msg: Msg, cx: &mut Context<Self>) {
        match msg {
            Msg::Stage(stage, detail) => {
                // 阶段迁移交给状态机；detail 只是这一段的进度细节。
                self.set_phase(match stage {
                    Stage::Enumerate => Phase::Enumerating,
                    _ => Phase::Hashing,
                });
                self.stage = Some(stage);
                self.stage_detail = detail;
            }
            Msg::Progress(stage, done, total, bytes) => {
                let ix = stage_index(stage);
                self.stage_done[ix] = done;
                if total > 0 {
                    self.stage_total[ix] = total;
                }
                self.stage_bytes[ix] = bytes;
                // 枚举阶段的 done 就是已扫文件数，实时反映到数字上。
                if stage == Stage::Enumerate {
                    self.stats.files_seen = done;
                }
                if stage == Stage::Prefix && total > 0 {
                    self.stats.candidates = total;
                }
                let now = Instant::now();
                let read: u64 = self.stage_bytes.iter().sum();
                if let Some((t0, b0)) = self.last_sample {
                    let dt = now.duration_since(t0).as_secs_f64();
                    if dt >= 0.3 {
                        self.rate_bps = (read.saturating_sub(b0)) as f64 / dt;
                        if self.rate_history.len() >= 30 {
                            self.rate_history.pop_front();
                        }
                        self.rate_history.push_back(self.rate_bps as f32);
                        self.last_sample = Some((now, read));
                    }
                } else {
                    self.last_sample = Some((now, read));
                }
            }
            Msg::File(kind, row) => {
                if kind == FileKind::Error {
                    if self.errors.len() >= 200 {
                        self.errors.pop_front();
                    }
                    self.errors.push_back(row.clone());
                }
                if self.feed.len() >= 200 {
                    self.feed.pop_front();
                }
                self.feed.push_back(FeedRow { row, kind });
            }
            Msg::Provisional(rows) => {
                // 前缀阶段的候选组：先给用户看，全量结束后会被精确结果替换。
                if rows.len() >= 2 {
                    let size = rows[0].size;
                    self.groups.push(GroupRow {
                        hash: [0; 32],
                        size,
                        files: rows,
                        provisional: true,
                    });
                    self.keep_dirty = true;
                }
            }
            Msg::Done(report, idx) => {
                self.adopt_index(idx);
                self.finish(report, false, cx);
            }
            Msg::Stopped(report, idx) => {
                self.adopt_index(idx);
                self.finish(report, true, cx);
            }
            Msg::SimilarStart(total) => {
                self.sim.running = true;
                self.sim.total = total;
                self.sim.done_n = 0;
                self.sim.failed = 0;
                self.sim.ever_run = false;
            }
            Msg::SimilarProgress(done, total) => {
                self.sim.done_n = done;
                if total > 0 {
                    self.sim.total = total;
                }
            }
            Msg::SimilarDone(groups, images, scanned, failed) => {
                self.sim.groups = groups;
                self.sim.images = images;
                self.sim.scanned = scanned;
                self.sim.failed = failed;
                self.sim.running = false;
                self.sim.pending = false;
                self.sim.ever_run = true;
                self.stopping = false;
                // 相似图跑完，这条通道的使命就结束了：整个句柄一起丢掉。
                self.job = None;
                self.banner = Some(format!(
                    "相似图：找到 {} 组（比对了 {} 张图片）",
                    self.sim.groups.len(),
                    scanned
                ));
            }
            Msg::Dims(list) => {
                for (path, wh) in list {
                    self.dims.insert(path, wh);
                }
                self.dims_loading = false;
                if !self.phase.is_active() && !self.sim.running {
                    self.job = None;
                }
                self.recompute_keep();
            }
        }
    }

    /// 关掉索引时内核不落盘，返回的是空 Stat；保留上一次的索引路径与条目。
    fn adopt_index(&mut self, idx: IndexStat) {
        if idx.path.as_os_str().is_empty() {
            self.index_stat.entries = 0;
            self.index_stat.hits = 0;
            self.index_stat.bytes = 0;
        } else {
            self.index_stat = idx;
        }
    }

    /// 组列表的虚拟列表尺寸表：行高固定 56，按可见组数缓存一次。
    pub(crate) fn ensure_row_sizes(&mut self, len: usize) {
        if self.results.rows_size.len() == len {
            return;
        }
        let row = gpui::size(gpui::px(0.), gpui::px(56.));
        self.results.rows_size = std::rc::Rc::new(vec![row; len]);
    }
}
