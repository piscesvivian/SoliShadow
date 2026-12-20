//! 域状态：一次扫描的输入、进度、结果与"保留/删除"判定。
//!
//! 判定层按设计文档 §5.2 必须可回退：所有改动都以 diff 形式进历史栈，
//! `Ctrl+Z` 逐条回退；执行之后历史栈冻结。

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::time::SystemTime;

use dupfind_core::{
    Confirm, DupGroup, FileEntry, FileKind, ProgressSink, ScanConfig, ScanReport, ScanStats, Stage,
};
use gpui_kit::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Setup,
    Progress,
    Results,
    Cache,
}

/// 结果页的排序口径。原型只有这三个：省空间最多、副本最多、时间最早。
///
/// 排序只改**显示顺序**，不动判定结果；切换后 selected 回到 0，
/// 免得选中态停在一个已经换了位置的组上。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Wasted,
    Copies,
    Created,
}

impl SortKey {
    pub const ALL: [SortKey; 3] = [SortKey::Wasted, SortKey::Copies, SortKey::Created];

    pub fn label(self) -> &'static str {
        match self {
            SortKey::Wasted => "释放空间",
            SortKey::Copies => "副本数",
            SortKey::Created => "创建时间",
        }
    }
}

impl Page {
    pub const ALL: [Page; 4] = [Page::Setup, Page::Progress, Page::Results, Page::Cache];

    pub fn title(self) -> &'static str {
        match self {
            Page::Setup => "扫描设置",
            Page::Progress => "扫描进度",
            Page::Results => "重复结果",
            Page::Cache => "缓存与索引",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Page::Setup => "选文件夹、确认级别，然后开扫",
            Page::Progress => "看清每一步在读什么，随时可以停",
            Page::Results => "按组判定，一次改一批",
            Page::Cache => "已经算过的文件不重复读",
        }
    }
}

#[derive(Clone)]
pub struct FileRow {
    pub path: PathBuf,
    pub name: String,
    pub dir: String,
    pub size: u64,
    /// 修改时间（拿不到就是 None）。用于「创建时间」排序，也是回收站还原时的线索。
    pub mtime: Option<SystemTime>,
}

impl FileRow {
    fn new(f: &FileEntry) -> Self {
        let mut row = Self::from_path(f.path.clone(), f.size);
        row.mtime = f.mtime;
        row
    }

    fn from_path(path: PathBuf, size: u64) -> Self {
        let name = path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let dir = path
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        Self {
            path,
            name,
            dir,
            size,
            mtime: None,
        }
    }

    pub fn is_image(&self) -> bool {
        matches!(
            self.path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase())
                .as_deref(),
            Some("jpg" | "jpeg" | "png" | "webp" | "gif" | "bmp" | "tif" | "tiff" | "avif")
        )
    }
}

#[derive(Clone)]
pub struct GroupRow {
    pub hash: [u8; 32],
    pub size: u64,
    pub files: Vec<FileRow>,
    /// 前缀阶段先报出来的候选组，还没做全量校验
    pub provisional: bool,
}

impl GroupRow {
    pub fn from_core(g: &DupGroup) -> Self {
        Self {
            hash: g.hash,
            size: g.size,
            files: g.files.iter().map(FileRow::new).collect(),
            provisional: g.confidence == Confirm::Sample,
        }
    }

    pub fn wasted(&self) -> u64 {
        self.size.saturating_mul(self.files.len().saturating_sub(1) as u64)
    }
}

#[allow(dead_code)] // Provisional 的首字段是分组键，UI 侧只用作提示
pub enum Msg {
    Stage(Stage, String),
    Candidate(FileRow),
    Error(FileRow),
    /// (文件大小, 临时重复组)：同前缀的候选先按大小聚起来
    Provisional(u64, Vec<FileRow>),
    Done(ScanReport, IndexStat),
    Stopped(ScanReport, IndexStat),
}

/// 一轮扫描结束后索引缓存的现状，给「缓存与索引」页展示。
#[derive(Clone, Debug, Default)]
pub struct IndexStat {
    pub path: PathBuf,
    pub entries: u64,
    pub hits: u64,
    pub bytes: u64,
}

/// 把内核的进度回调接到 channel 上。前缀/全量在 rayon 线程里跑，所以只发、不改状态。
pub struct ChannelSink {
    tx: Sender<Msg>,
    stop: Arc<AtomicBool>,
}

impl ProgressSink for ChannelSink {
    fn stage(&self, stage: Stage, detail: &str) {
        let _ = self.tx.send(Msg::Stage(stage, detail.to_string()));
    }

    fn file(&self, kind: FileKind, path: &Path, size: u64) {
        let row = FileRow::from_path(path.to_path_buf(), size);
        match kind {
            FileKind::Candidate => {
                let _ = self.tx.send(Msg::Candidate(row));
            }
            FileKind::Error => {
                let _ = self.tx.send(Msg::Error(row));
            }
            _ => {}
        }
    }

    fn provisional(&self, size: u64, files: &[FileEntry]) {
        let _ = size;
        let rows: Vec<FileRow> = files.iter().map(FileRow::new).collect();
        let _ = self.tx.send(Msg::Provisional(0, rows));
    }

    fn cancelled(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}

/// 对比视图的两种看法：拖动分割线，或者左右并排。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CompareMode {
    Split,
    Side,
}

impl CompareMode {
    pub const ALL: [CompareMode; 2] = [CompareMode::Split, CompareMode::Side];

    pub fn label(self) -> &'static str {
        match self {
            CompareMode::Split => "拖动分割",
            CompareMode::Side => "并排",
        }
    }
}

/// 当前正在对比的一组里的两张图。
///
/// 组内可能有三五张，所以用 a/b 两个下标而不是只认前两张：
/// 底部的缩略图条负责改写这两个下标。
#[derive(Clone, Copy)]
pub struct Compare {
    pub a: usize,
    pub b: usize,
    /// 分割线位置（0..1），只有 Split 模式用
    pub split: f32,
    pub mode: CompareMode,
}

/// 组里最早的那个文件时间；拿不到时间戳的排在最后（`None` 视为最大）。
fn group_oldest(g: &GroupRow) -> Option<SystemTime> {
    g.files.iter().filter_map(|f| f.mtime).min()
}

/// 扫描线程收尾时把索引落盘，并把现状带回 UI 线程。
///
/// 放在扫描线程里做，是因为保存要写几十 MB，放 UI 线程会卡住一帧。
fn save_index(cache: Option<dupfind_core::SharedIndex>) -> IndexStat {
    let Some(cache) = cache else {
        return IndexStat::default();
    };
    let Ok(mut g) = cache.lock() else {
        return IndexStat::default();
    };
    let bytes = g.save().unwrap_or(0);
    IndexStat {
        path: g.path().to_path_buf(),
        entries: g.len() as u64,
        hits: g.hits(),
        bytes,
    }
}

/// 索引文件的默认落点：`%LOCALAPPDATA%\dupfind\index.bin`。
pub fn default_index_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("dupfind").join("index.bin")
}

pub struct AppState {
    pub page: Page,
    /// 结果页排序口径
    pub sort: SortKey,
    /// 上一次 render 拿到的窗口尺寸（逻辑像素）。三栏宽度用显式像素算，
    /// 不靠 flex 分配——GPUI 里 flex 子的 min-content 会把预览列挤出窗口。
    pub frame: (f32, f32),
    pub roots: Vec<PathBuf>,
    pub min_size: u64,
    /// 主题与语言偏好（落盘保存，见 prefs.rs）
    pub prefs: crate::prefs::Prefs,
    pub confirm: Confirm,
    /// 是否显示执行前的 dry-run 确认层（纯 UI 状态，不影响判定结果）
    pub confirm_execute: bool,

    pub scanning: bool,
    pub stopping: bool,
    pub stage: Option<Stage>,
    pub stage_detail: String,
    pub stats: ScanStats,
    pub feed: VecDeque<FileRow>,
    pub errors: VecDeque<FileRow>,

    pub groups: Vec<GroupRow>,
    pub selected: usize,
    pub focus_file: usize,

    /// 当前判定为"保留"的文件。删除集合 = 结果里其余的文件 − 保护区。
    pub keep: HashSet<PathBuf>,
    pub history: Vec<Vec<(PathBuf, bool)>>,
    pub redo: Vec<Vec<(PathBuf, bool)>>,
    pub debug_once: bool,
    /// 撤销过的步骤，按「重做」原样再来一遍
    pub protected: HashSet<PathBuf>,

    pub banner: Option<String>,
    /// 打开中的对比视图；None 表示在正常的结果页
    pub compare: Option<Compare>,
    /// 最近一次改判的提示，固定在底部执行条的槽位里显示（不挂规则栏、不挤列表）。
    pub last_action: Option<String>,
    pub executed: Option<String>,

    /// 上一轮扫描结束时索引缓存的状态
    pub index_stat: IndexStat,
    /// 缩略图：原图路径 → 已生成的缩略图路径。
    pub thumbs: HashMap<PathBuf, PathBuf>,
    /// 组列表（虚拟列表）的尺寸表：行高固定，按组数缓存，不每帧重建。
    pub rows_size: std::rc::Rc<Vec<gpui::Size<gpui::Pixels>>>,
    /// 左侧导航是否展开（原型里 56 / 186 两种宽度）。
    pub rail_wide: bool,
    /// 正在后台生成的，防止同一张图排好几次任务。
    pub thumbs_pending: crate::thumbs::Pending,
    pub(crate) rx: Option<Receiver<Msg>>,
    pub(crate) stop: Arc<AtomicBool>,
    _poll: Option<Task<()>>,
}

impl AppState {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut me = Self {
            page: Page::Setup,
            sort: SortKey::Wasted,
            frame: (1440., 900.),
            roots: Vec::new(),
            min_size: 64 * 1024,
            prefs: crate::prefs::Prefs::boot(),
            confirm: Confirm::Full,
            confirm_execute: false,
            scanning: false,
            stopping: false,
            stage: None,
            stage_detail: String::new(),
            stats: ScanStats::default(),
            feed: VecDeque::new(),
            errors: VecDeque::new(),
            groups: Vec::new(),
            selected: 0,
            focus_file: 0,
            keep: HashSet::new(),
            history: Vec::new(),
            redo: Vec::new(),
            debug_once: false,
            protected: HashSet::new(),
            banner: None,
            compare: None,
            index_stat: IndexStat {
                path: default_index_path(),
                ..Default::default()
            },
            thumbs: HashMap::new(),
            rows_size: std::rc::Rc::new(Vec::new()),
            rail_wide: false,
            thumbs_pending: Default::default(),
            last_action: None,
            executed: None,
            rx: None,
            stop: Arc::new(AtomicBool::new(false)),
            _poll: None,
        };
        me.start_polling(cx);
        // 注意：DUPDEMO 只在 `Shell::new` 里处理一次。两处都处理会连着开两次扫描，
        // 第二次把第一次的进度和结果清空，于是出现"进度停在 0/4、结果列表是空的"。
        me
    }

    /// 每 80ms 把后台线程攒下的消息搬进状态。高频但不空转：没有消息就不 notify。
    fn start_polling(&mut self, cx: &mut Context<Self>) {
        self._poll = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(80))
                    .await;
                let alive = this
                    .update(cx, |state, cx| {
                        state.drain(cx);
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        }));
    }

    fn drain(&mut self, cx: &mut Context<Self>) {
        // 先把消息搬到一个临时 Vec 再处理：不然 `&self.rx` 的不可变借用会和 `apply` 的
        // `&mut self` 撞车。顺手也把"处理消息"和"读 channel"分开，日志更干净。
        let mut batch = Vec::new();
        if let Some(rx) = &self.rx {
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
        cx.notify();
    }

    fn apply(&mut self, msg: Msg, cx: &mut Context<Self>) {
        match msg {
            Msg::Stage(stage, detail) => {
                self.stage = Some(stage);
                self.stage_detail = detail;
            }
            Msg::Candidate(row) => {
                self.push_feed(row);
            }
            Msg::Error(row) => {
                if self.errors.len() >= 200 {
                    self.errors.pop_front();
                }
                self.errors.push_back(row);
            }
            Msg::Provisional(_, rows) => {
                // 前缀阶段的候选组：先给用户看，全量结束后会被精确结果替换。
                if rows.len() >= 2 {
                    let size = rows[0].size;
                    self.groups.push(GroupRow {
                        hash: [0; 32],
                        size,
                        files: rows,
                        provisional: true,
                    });
                }
            }
            Msg::Done(report, idx) => {
                self.index_stat = idx;
                self.finish(report, false, cx);
            }
            Msg::Stopped(report, idx) => {
                self.index_stat = idx;
                self.finish(report, true, cx);
            }
        }
    }

    /// 组列表的虚拟列表尺寸表：行高固定 60，按组数缓存一次。
    pub(crate) fn ensure_row_sizes(&mut self) {
        if self.rows_size.len() == self.groups.len() {
            return;
        }
        let row = gpui::size(gpui::px(0.), gpui::px(60.));
        self.rows_size = std::rc::Rc::new(vec![row; self.groups.len()]);
    }

    fn push_feed(&mut self, row: FileRow) {        if self.feed.len() >= 200 {
            self.feed.pop_front();
        }
        self.feed.push_back(row);
    }

    fn finish(&mut self, report: ScanReport, stopped: bool, cx: &mut Context<Self>) {
        self.stats = report.stats;
        self.groups = report.groups.iter().map(GroupRow::from_core).collect();
        self.resort();
        self.selected = 0;
        self.focus_file = 0;
        self.scanning = false;
        self.stopping = false;
        self.stage = None;
        self.rx = None;
        self.keep = self.default_keep();
        self.history.clear();
        self.banner = if stopped {
            Some(format!(
                "已中止 · 只确认了 {} 组，结果是部分的",
                self.groups.len()
            ))
        } else if self.groups.is_empty() {
            Some("扫描完成，没有找到重复文件".to_string())
        } else {
            None
        };
        if self.page == Page::Progress {
            self.page = Page::Results;
        }
        cx.notify();
    }

    fn default_keep(&self) -> HashSet<PathBuf> {
        // 内核已按"无副本标记 > 名字短 > 目录浅"排好序，第一项即建议保留项。
        let mut set = HashSet::new();
        for g in &self.groups {
            if let Some(first) = g.files.first() {
                set.insert(first.path.clone());
            }
        }
        set
    }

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

    pub fn pick_folder(&mut self, cx: &mut Context<Self>) {
        let picked = rfd::FileDialog::new().pick_folder();
        if let Some(path) = picked {
            self.add_root(path, cx);
        }
    }

    /// 从设置页专门挑一个「保护区」目录。
    ///
    /// 之前保护区只能在预览里按当前文件所在目录加，误删后就找不回来了；
    /// 这里给一个独立入口，等于把"配置回来"的路径补上。
    pub fn pick_protect_dir(&mut self, cx: &mut Context<Self>) {
        let picked = rfd::FileDialog::new().pick_folder();
        if let Some(path) = picked {
            if self.protected.insert(path) {
                self.last_action = Some("已加入保护区".to_string());
            }
            cx.notify();
        }
    }

    pub fn start_scan(&mut self, cx: &mut Context<Self>) {
        if self.roots.is_empty() || self.scanning {
            return;
        }
        let cfg = ScanConfig {
            min_size: self.min_size,
            confirm: self.confirm,
            follow_links: false,
            // 索引就挂在固定路径上：删完再扫不必重算没动过的文件。
            cache: Some(dupfind_core::index::shared(self.index_stat.path.clone())),
        };
        let roots = self.roots.clone();

        self.groups.clear();
        self.feed.clear();
        self.errors.clear();
        self.keep.clear();
        self.history.clear();
        self.stats = ScanStats::default();
        self.banner = None;
        self.executed = None;
        self.scanning = true;
        self.stopping = false;
        self.stage = Some(Stage::Enumerate);
        self.stage_detail = String::new();
        self.page = Page::Progress;

        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        let stop = Arc::new(AtomicBool::new(false));
        self.stop = stop.clone();

        std::thread::spawn(move || {
            let sink = ChannelSink {
                tx: tx.clone(),
                stop: stop.clone(),
            };
            let report = dupfind_core::scan(&roots, &cfg, &sink);
            let idx = save_index(cfg.cache.clone());
            let msg = if stop.load(Ordering::Relaxed) {
                Msg::Stopped(report, idx)
            } else {
                Msg::Done(report, idx)
            };
            let _ = tx.send(msg);
        });

        cx.notify();
    }

    pub fn stop_scan(&mut self, cx: &mut Context<Self>) {
        if self.scanning {
            self.stopping = true;
            self.stop.store(true, Ordering::Relaxed);
            cx.notify();
        }
    }

    // ── 判定 ───────────────────────────────────────────────────────────

    pub fn is_kept(&self, path: &Path) -> bool {
        if let Some(dir) = path.parent() {
            if self.protected.contains(dir) {
                return true;
            }
        }
        self.keep.contains(path)
    }

    fn record(&mut self, diff: Vec<(PathBuf, bool)>) {
        if diff.is_empty() {
            return;
        }
        self.last_action = Some(format!("改判 {} 项 · 可撤销", diff.len()));
        // 新的改判会分叉，旧的重做路径作废。
        self.redo.clear();
        if self.history.len() >= 40 {
            self.history.remove(0);
        }
        self.history.push(diff);
    }

    /// 打开对比视图。组内不足两张就什么都不做。
    pub fn open_compare(&mut self, cx: &mut Context<Self>) {
        let ok = self
            .selected_group()
            .map(|g| g.files.len() >= 2)
            .unwrap_or(false);
        if !ok {
            return;
        }
        self.compare = Some(Compare {
            a: 0,
            b: 1,
            split: 0.5,
            mode: CompareMode::Split,
        });
        cx.notify();
    }

    pub fn close_compare(&mut self, cx: &mut Context<Self>) {
        self.compare = None;
        cx.notify();
    }

    pub fn set_compare_mode(&mut self, mode: CompareMode, cx: &mut Context<Self>) {
        if let Some(c) = self.compare.as_mut() {
            c.mode = mode;
            cx.notify();
        }
    }

    /// 拖动分割线。夹到 2%–98%，免得拖到边上把某一侧完全吃掉、找不回来。
    pub fn set_compare_split(&mut self, f: f32, cx: &mut Context<Self>) {
        if let Some(c) = self.compare.as_mut() {
            c.split = f.clamp(0.02, 0.98);
            cx.notify();
        }
    }

    /// 底部缩略图条里点某张：`as_a` 决定改写 A 还是 B。
    pub fn set_compare_side(&mut self, as_a: bool, ix: usize, cx: &mut Context<Self>) {
        if let Some(c) = self.compare.as_mut() {
            if as_a {
                c.a = ix;
            } else {
                c.b = ix;
            }
            cx.notify();
        }
    }

    /// 保证这张图有缩略图可用。没有就排一个后台任务，UI 先画占位。
    ///
    /// 关键点：`cx.background_executor()` 里只做解码 + 写盘，不碰实体；
    /// 生成完了再 `update` 回 UI 线程插表并 `notify`。
    pub fn ensure_thumb(&mut self, path: &Path, size: u64, mtime: Option<SystemTime>, cx: &mut Context<Self>) {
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
                self.last_action = Some(format!("已清 {n} 张缩略图"));
            }
            Err(e) => self.banner = Some(format!("清空缩略图失败：{e}")),
        }
        cx.notify();
    }

    /// 清空索引缓存（磁盘上的也删掉）。下次扫描会重新算一遍。
    pub fn clear_index(&mut self, cx: &mut Context<Self>) {
        let mut idx = dupfind_core::Index::open(self.index_stat.path.clone());
        match idx.clear() {
            Ok(()) => {
                self.index_stat.entries = 0;
                self.index_stat.bytes = 0;
                self.index_stat.hits = 0;
                self.last_action = Some("索引已清空".to_string());
            }
            Err(e) => {
                self.banner = Some(format!("清空索引失败：{e}"));
            }
        }
        cx.notify();
    }

    /// 切换排序口径。排序不碰判定，只改顺序，所以不需要写历史栈。
    pub fn set_sort(&mut self, key: SortKey, cx: &mut Context<Self>) {
        if self.sort == key {
            return;
        }
        self.sort = key;
        self.resort();
        self.selected = 0;
        self.focus_file = 0;
        cx.notify();
    }

    pub fn resort(&mut self) {
        match self.sort {
            SortKey::Wasted => self
                .groups
                .sort_by_key(|g| std::cmp::Reverse(g.wasted())),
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
                    ka.is_none()
                        .cmp(&kb.is_none())
                        .then_with(|| ka.cmp(&kb))
                });
            }
        }
    }

    pub fn toggle_keep(&mut self, path: PathBuf, cx: &mut Context<Self>) {        let was = self.is_kept(&path);
        if was {
            self.keep.remove(&path);
        } else {
            self.keep.insert(path.clone());
        }
        self.record(vec![(path, was)]);
        cx.notify();
    }

    /// 组内只留这一个。
    pub fn keep_only(&mut self, group: usize, file: usize, cx: &mut Context<Self>) {
        let Some(g) = self.groups.get(group) else { return };
        let target = g.files[file].path.clone();
        let mut diff = Vec::new();
        let files: Vec<PathBuf> = g.files.iter().map(|f| f.path.clone()).collect();
        for p in files {
            let was = self.is_kept(&p);
            let now = p == target;
            if was != now {
                diff.push((p.clone(), was));
                if now {
                    self.keep.insert(p);
                } else {
                    self.keep.remove(&p);
                }
            }
        }
        self.record(diff);
        cx.notify();
    }

    /// 全部保留 —— 覆盖式操作，天然可撤销。
    pub fn keep_all(&mut self, cx: &mut Context<Self>) {
        let mut diff = Vec::new();
        let all: Vec<PathBuf> = self
            .groups
            .iter()
            .flat_map(|g| g.files.iter().map(|f| f.path.clone()))
            .collect();
        for p in all {
            if !self.keep.contains(&p) {
                self.keep.insert(p.clone());
                diff.push((p, false));
            }
        }
        self.record(diff);
        cx.notify();
    }

    /// 回到规则判定：每组只留第一项（名字最像原件的那份）。
    pub fn restore_rules(&mut self, cx: &mut Context<Self>) {
        let mut diff = Vec::new();
        let all: Vec<PathBuf> = self
            .groups
            .iter()
            .flat_map(|g| g.files.iter().map(|f| f.path.clone()))
            .collect();
        for p in all {
            let was = self.keep.contains(&p);
            if was {
                self.keep.remove(&p);
                diff.push((p, true));
            }
        }
        for g in &self.groups {
            if let Some(first) = g.files.first() {
                self.keep.insert(first.path.clone());
            }
        }
        self.record(diff);
        cx.notify();
    }

    pub fn undo(&mut self, cx: &mut Context<Self>) {
        if let Some(diff) = self.history.pop() {
            let n = diff.len();
            for (p, was) in diff.iter().rev() {
                if *was {
                    self.keep.insert(p.clone());
                } else {
                    self.keep.remove(p);
                }
            }
            // 撤下的整步留着，重做时可以原样再压回去。
            self.redo.push(diff);
            self.last_action = Some(format!("已撤销上一步 · {n} 项"));
            cx.notify();
        }
    }

    pub fn redo(&mut self, cx: &mut Context<Self>) {
        if let Some(diff) = self.redo.pop() {
            let n = diff.len();
            for (p, was) in diff.iter() {
                if *was {
                    self.keep.remove(p);
                } else {
                    self.keep.insert(p.clone());
                }
            }
            self.history.push(diff);
            self.last_action = Some(format!("已重做 · {n} 项"));
            cx.notify();
        }
    }

    pub fn protect_dir(&mut self, dir: PathBuf, cx: &mut Context<Self>) {
        if self.protected.contains(&dir) {
            self.protected.remove(&dir);
        } else {
            self.protected.insert(dir);
        }
        cx.notify();
    }

    pub fn delete_paths(&self) -> Vec<PathBuf> {
        self.groups
            .iter()
            .flat_map(|g| g.files.iter())
            .filter(|f| !self.is_kept(&f.path))
            .map(|f| f.path.clone())
            .collect()
    }

    pub fn pending_bytes(&self) -> u64 {
        self.groups
            .iter()
            .flat_map(|g| g.files.iter())
            .filter(|f| !self.is_kept(&f.path))
            .map(|f| f.size)
            .sum()
    }

    pub fn execute(&mut self, cx: &mut Context<Self>) {
        let paths = self.delete_paths();
        if paths.is_empty() {
            self.banner = Some("没有需要删除的文件".to_string());
            cx.notify();
            return;
        }
        match trash::delete_all(&paths) {
            Ok(()) => {
                self.executed = Some(format!("已把 {} 个文件移入回收站", paths.len()));
                self.banner = Some(format!(
                    "已把 {} 个文件移入回收站，可释放 {}",
                    paths.len(),
                    human(self.pending_bytes())
                ));
                // 执行后结果作废：再扫一次才是干净的。
                self.groups.clear();
                self.keep.clear();
                self.history.clear();
                self.page = Page::Setup;
            }
            Err(err) => {
                self.banner = Some(format!("删除失败：{err}"));
            }
        }
        cx.notify();
    }
}

pub fn human(n: u64) -> String {
    const U: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024.0 && i < U.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{v:.0} {}", U[i])
    } else {
        format!("{v:.1} {}", U[i])
    }
}



impl AppState {
    /// 切主题：先落盘 + 写全局，再同步组件库主题（按钮/复选框等组件的配色跟它走）。
    pub(crate) fn set_dark(&mut self, dark: bool, cx: &mut Context<Self>) {
        self.prefs.dark = dark;
        self.prefs.apply();
        gpui_kit::component::Theme::update(cx, |theme| {
            theme.mode = if dark {
                gpui_kit::component::ThemeMode::Dark
            } else {
                gpui_kit::component::ThemeMode::Light
            };
        });
        cx.notify();
    }

    pub(crate) fn set_en(&mut self, en: bool, cx: &mut Context<Self>) {
        self.prefs.en = en;
        self.prefs.apply();
        cx.notify();
    }
}
