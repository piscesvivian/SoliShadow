//! 一次扫描的句柄：线程、消息通道、暂停 / 取消令牌都归它管。
//!
//! 之前这些散在 `AppState` 的四个字段里（`rx` / `tx` / `stop` / `pause`），
//! 状态机与线程控制搅在一起。现在 AppState 只留一个 `Option<ScanJob>`，
//! 任务自己的生命周期自己负责。
//!
//! 通道里跑的是 `crate::state::Msg`：它是"后台线程 → 状态"的单向消息，
//! 所以这一层会引用 `state` 的类型，反过来 `state` 只拿句柄，不碰线程细节。

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};

use solishadow_core::{
    DeviceStat, DupGroup, FileEntry, FileKind, ProgressSink, ScanConfig, ScanStats, Stage,
};

use crate::state::{FileRow, GroupRow, IndexStat, Msg};

pub struct ScanJob {
    /// 收消息的一端。`None` 表示通道已关，只剩线程在做最后的收尾。
    rx: Option<Receiver<Msg>>,
    tx: Sender<Msg>,
    cancel: Arc<AtomicBool>,
    pause: Arc<AtomicBool>,
}

impl ScanJob {
    /// 只开一条通道：读图片尺寸这类临时任务只需要收发消息。
    pub fn channel() -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        Self {
            rx: Some(rx),
            tx,
            cancel: Arc::new(AtomicBool::new(false)),
            pause: Arc::new(AtomicBool::new(false)),
        }
    }

    /// 起一次扫描。收尾（落盘索引、必要时接着跑相似图）都在线程里做完。
    pub fn scan(roots: Vec<PathBuf>, cfg: ScanConfig) -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let pause = Arc::new(AtomicBool::new(false));
        let sink_tx = tx.clone();
        let stop = cancel.clone();
        let hold = pause.clone();
        let cache = cfg.cache.clone();
        let collect_images = cfg.collect_images;
        std::thread::spawn(move || {
            let sink = ChannelSink {
                tx: sink_tx.clone(),
                stop: stop.clone(),
                pause: hold.clone(),
            };
            let report = solishadow_core::scan(&roots, &cfg, &sink);
            // 索引落盘要写几十 MB，留在扫描线程里做：UI 线程不该卡这一帧。
            let idx = save_index(cache);
            let stopped = stop.load(Ordering::Relaxed);
            let images: Vec<FileRow> = report.images.iter().map(FileRow::new).collect();
            let _ = sink_tx.send(if stopped {
                Msg::Stopped(report, idx)
            } else {
                Msg::Done(report, idx)
            });
            if collect_images && !stopped {
                run_similar(&sink_tx, images, stop, hold);
            }
        });
        Self {
            rx: Some(rx),
            tx,
            cancel,
            pause,
        }
    }

    /// 对已有的图片清单重跑一遍相似图比对（不必重扫）。
    pub fn similar(images: Vec<FileRow>) -> Self {
        let job = Self::channel();
        let tx = job.tx.clone();
        let stop = job.cancel.clone();
        let hold = job.pause.clone();
        std::thread::spawn(move || run_similar(&tx, images, stop, hold));
        job
    }

    /// 取消息的一端。通道已关时返回 `None`。
    pub fn rx(&self) -> Option<&Receiver<Msg>> {
        self.rx.as_ref()
    }

    /// 复制一份发送端：读尺寸这类旁挂任务只借通道发消息。
    pub fn sender(&self) -> Sender<Msg> {
        self.tx.clone()
    }

    /// 请求停止。扫描线程在下一次检查点醒来后自行收尾。
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn set_paused(&self, on: bool) {
        self.pause.store(on, Ordering::Relaxed);
    }
}

/// 相似图比对的整套消息：开始 → 进度 → 结束。
///
/// 相似图与扫描共用一条通道，所以 `Done` 与 `Similar*` 会连着到。
fn run_similar(
    tx: &Sender<Msg>,
    mut images: Vec<FileRow>,
    stop: Arc<AtomicBool>,
    pause: Arc<AtomicBool>,
) {
    let _ = tx.send(Msg::SimilarStart(images.len() as u64));
    let run = crate::similar::run(
        &mut images,
        solishadow_core::similar::MAX_DISTANCE,
        |done, total| {
            let _ = tx.send(Msg::SimilarProgress(done, total));
        },
        &|| stop.load(Ordering::Relaxed),
        &|| pause.load(Ordering::Relaxed),
    );
    let _ = tx.send(Msg::SimilarDone(
        run.groups,
        images,
        run.scanned,
        run.failed,
    ));
}

/// 扫描线程收尾时把索引落盘，并把现状带回 UI 线程。
///
/// 条数与字节数都取**落盘之后**的真实值：全命中的第二轮一行都不用写，
/// 但索引文件照样在磁盘上，「索引大小」不能因此显示成「—」。
fn save_index(cache: Option<solishadow_core::SharedIndex>) -> IndexStat {
    let Some(cache) = cache else {
        return IndexStat::default();
    };
    let Ok(mut g) = cache.lock() else {
        return IndexStat::default();
    };
    let saved = g.save().unwrap_or_default();
    IndexStat {
        path: g.path().to_path_buf(),
        entries: saved.entries,
        bytes: saved.bytes,
    }
}

/// 内核的阶段副标题是中文（core 不认识界面语言），英文界面下在这里翻一遍。
///
/// 只覆盖 core 真正会发出的几种句式；认不出来的原样透传，不会吞字。
fn localize_stage(detail: &str) -> String {
    if !crate::prefs::en() {
        return detail.to_string();
    }
    if let Some(rest) = detail.strip_prefix("NTFS 直读 · ") {
        if let Some(n) = rest.strip_suffix(" 个文件") {
            return format!("NTFS direct read · {n} files");
        }
    }
    let suffixes: [(&str, &str); 4] = [
        (" 个前缀相同", " files share the prefix"),
        (" 个候选", " candidates"),
        (" 个位置", " locations"),
        (" 个文件", " files"),
    ];
    for (zh, en) in suffixes {
        if let Some(n) = detail.strip_suffix(zh) {
            return format!("{n}{en}");
        }
    }
    if detail == "逐组复核" {
        return "Byte check per group".to_string();
    }
    detail.to_string()
}

/// 把内核的进度回调接到通道上。前缀 / 全量在 rayon 线程里跑，所以只发、不改状态。
pub struct ChannelSink {
    tx: Sender<Msg>,
    stop: Arc<AtomicBool>,
    pause: Arc<AtomicBool>,
}

impl ProgressSink for ChannelSink {
    fn stage(&self, stage: Stage, detail: &str) {
        let _ = self.tx.send(Msg::Stage(stage, localize_stage(detail)));
    }

    fn progress(&self, stage: Stage, done: u64, total: u64, bytes: u64) {
        let _ = self.tx.send(Msg::Progress(stage, done, total, bytes));
    }

    fn file(&self, kind: FileKind, path: &Path, size: u64) {
        let row = FileRow::from_path(path.to_path_buf(), size);
        let _ = self.tx.send(Msg::File(kind, row));
    }

    /// 枚举完就把文件清单与每位置统计推给界面：这一步之前一个字节内容都没读。
    fn enumerated(&self, stats: &ScanStats, devices: &[DeviceStat]) {
        let _ = self.tx.send(Msg::Enumerated(*stats, devices.to_vec()));
    }

    /// 前缀阶段的候选组：同前缀桶一满 2 个就来一条，之后每翻一倍再来。
    fn candidate_group(&self, size: u64, prefix: &[u8; 32], files: &[FileEntry]) {
        if files.len() < 2 {
            return;
        }
        let rows: Vec<FileRow> = files.iter().map(FileRow::new).collect();
        let _ = self.tx.send(Msg::CandidateGroup {
            size,
            prefix: *prefix,
            files: rows,
        });
    }

    /// 一个候选组定案：用精确组顶替占位组，界面里那一行不会被清空重排。
    fn resolve_group(&self, size: u64, prefix: &[u8; 32], groups: &[DupGroup]) {
        let rows: Vec<GroupRow> = groups.iter().map(GroupRow::from_core).collect();
        let _ = self.tx.send(Msg::Resolved {
            size,
            prefix: *prefix,
            groups: rows,
        });
    }

    fn cancelled(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    fn paused(&self) -> bool {
        self.pause.load(Ordering::Relaxed)
    }
}
