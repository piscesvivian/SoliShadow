//! `AppState` 的字段与构造：一份状态装下页面、扫描进度、结果与判定。
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use solishadow_core::{Confirm, ScanStats, Stage};
use gpui_kit::*;

use super::*;
use crate::services::scan::ScanJob;

pub struct AppState {
    pub page: Page,
    /// 结果页私有状态（排序 / 页签 / 搜索框 / 展开位）
    pub results: crate::pages::results::ResultsState,
    /// 相似图页私有状态
    pub sim: crate::pages::sim::SimState,
    /// 进度页私有状态
    pub progress: crate::pages::progress::ProgressState,
    /// 对比页私有状态
    pub cmp: crate::pages::compare::CompareState,
    /// 上一次 render 拿到的窗口尺寸（逻辑像素）。三栏宽度用显式像素算，
    /// 不靠 flex 分配——GPUI 里 flex 子的 min-content 会把预览列挤出窗口。
    pub frame: (f32, f32),
    pub roots: Vec<PathBuf>,
    pub min_size: u64,
    /// 采样窗口（字节）：前缀阶段每个候选读多少。默认 8 KiB，越小读盘越少、假候选越多。
    pub prefix_len: usize,
    /// 只比对图片
    pub images_only: bool,
    /// 使用索引列表：只影响快慢，不影响结果集，所以不算过期条件
    pub use_index: bool,
    /// 允许 NTFS 直读枚举（拿不到卷句柄自动回退，只影响快慢）
    pub use_mft: bool,
    /// 慢盘自动降级：预计全量读取超过 30 分钟时改用采样确认（影响结果集）
    pub slow_auto: bool,
    /// 主题与语言偏好（落盘保存，见 prefs.rs）
    pub prefs: crate::prefs::Prefs,
    /// 系统当前是不是深色（窗口建好时读一次）：主题选「跟随系统」时用它。
    pub system_dark: bool,
    pub confirm: Confirm,
    /// 是否显示执行前的 dry-run 确认层（纯 UI 状态，不影响判定结果）
    pub confirm_execute: bool,

    /// 扫描生命周期（见 [`super::phase`]）。`Confirming` 不存这里，由 `confirm_execute` 决定。
    pub(crate) phase: Phase,
    // ── 以下三个是由 `set_phase()` 单向同步的兼容投影，新逻辑一律判 `Phase` ──
    pub scanning: bool,
    pub stopping: bool,
    /// 用户暂停中（内核在文件粒度上原地等待）
    pub paused: bool,
    pub stage: Option<Stage>,
    pub stage_detail: String,
    pub stats: ScanStats,
    pub feed: VecDeque<FeedRow>,
    /// 流水的累计计数：窗口只留最近 100 条，这三个数不随淘汰回退。
    pub feed_counts: FeedTally,
    pub errors: VecDeque<FileRow>,
    /// 四段各自的进度与读到的字节
    pub stage_done: [u64; 4],
    pub stage_total: [u64; 4],
    pub stage_bytes: [u64; 4],
    /// 瞬时吞吐（字节/秒）与上次采样
    pub rate_bps: f64,
    /// 最近 30 次吞吐采样，画进度页的柱子
    pub rate_history: VecDeque<f32>,
    pub last_sample: Option<(Instant, u64)>,
    pub scan_started: Option<Instant>,
    pub scan_elapsed: Option<Duration>,

    pub groups: Vec<GroupRow>,
    /// (大小, 哈希) → `groups` 里的下标。流式扫描时每个候选组会被反复更新，
    /// 没有这张表就只能线性找，百万文件规模下会退化成 O(n²)。
    ///
    /// 只在 `groups` 顺序变化时由 [`AppState::reindex`] 重建：追加 / 就地替换
    /// 都不影响已有下标，所以扫描过程中它一直是准的。
    pub(crate) gidx: HashMap<(u64, [u8; 32]), usize>,
    /// 有新组进来、但还没重算保留项。前缀阶段结束会一口气灌进几千个候选组，
    /// 逐条重算等于每来一组就把全库算一遍，必须攒到这一批处理完再算一次。
    pub keep_dirty: bool,
    /// 选中项在**可见列表**里的下标，不是 groups 的下标
    pub selected: usize,
    pub focus_file: usize,

    /// 规则链（有序、可开关）
    pub rules: RuleState,
    /// 手动改判：路径 → 保留(true)/删除(false)。没进表的文件按规则判定。
    pub overrides: HashMap<PathBuf, bool>,
    /// 规则 + 覆盖 + 保护区的求值结果：当前判定为"保留"的文件。
    pub keep: HashSet<PathBuf>,
    pub history: Vec<Step>,
    pub redo: Vec<Step>,
    pub debug_once: bool,
    /// 保护区（文件夹级，前缀匹配）；命中的文件永不计入待删
    pub protected: HashSet<PathBuf>,

    pub banner: Option<String>,
    /// 「清理缓存…」的确认层：清索引是不可逆的本地操作，先问一句再动手。
    pub confirm_clear_index: bool,
    /// 右键菜单：(窗口坐标 x, y, 目标文件)。None 表示菜单关着。
    pub ctx_menu: Option<(f32, f32, PathBuf)>,
    /// 最近一次改判的提示，固定在底部执行条的槽位里显示（不挂规则栏、不挤列表）。
    pub last_action: Option<String>,
    pub executed: Option<String>,
    /// 最近一次删除的记录，用于执行后撤销（按记录里的回收站条目还原）
    pub last_deleted: Option<crate::ops::OpRecord>,
    /// 同时找相似图片（v1.1）：精确重复之后再跑一遍感知重复。
    pub similar: bool,
    /// 中止诊断条
    pub abort: Option<AbortInfo>,
    /// 产出当前结果时用的配置；None 表示还没扫过
    pub scan_snapshot: Option<ScanSnapshot>,
    pub ever_scanned: bool,

    /// 上一轮扫描结束时索引缓存的状态
    pub index_stat: IndexStat,
    /// 上一轮按位置拆开的设备统计（介质、并发、文件数、读取字节）
    pub devices: Vec<solishadow_core::DeviceStat>,
    /// 当前位置列表的介质计划；按 `roots` 缓存，避免每帧都做存储 IOCTL。
    pub media_plans: Vec<solishadow_core::RootPlan>,
    pub(crate) media_plans_for: Vec<PathBuf>,
    /// 缩略图：原图路径 → 已生成的缩略图路径。
    pub thumbs: HashMap<PathBuf, PathBuf>,
    /// 图片尺寸缓存（规则④「像素更高」与预览用）。`None` = 读过但读不出。
    pub dims: HashMap<PathBuf, Option<(u32, u32)>>,
    pub dims_loading: bool,
    /// 正在后台生成的，防止同一张图排好几次任务。
    pub thumbs_pending: crate::thumbs::Pending,

    /// 当前扫描 / 相似图任务：线程、通道、暂停与取消令牌都在句柄里。
    /// `None` 表示后台没有任务在跑。
    pub(crate) job: Option<ScanJob>,
    pub(crate) _poll: Option<Task<()>>,
}

impl AppState {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut me = Self {
            page: Page::Setup,
            results: Default::default(),
            sim: Default::default(),
            progress: Default::default(),
            cmp: Default::default(),
            frame: (1440., 900.),
            roots: Vec::new(),
            min_size: 64 * 1024,
            prefix_len: solishadow_core::PREFIX_LEN_SAMPLE,
            images_only: true,
            use_index: true,
            use_mft: true,
            slow_auto: true,
            prefs: crate::prefs::Prefs::boot(),
            // 窗口建好之前不知道系统外观；Shell 拿到窗口后会立刻校正。
            system_dark: true,
            // 默认采样：全量确认要把前缀撞上的文件整份读一遍，几十万文件在移动硬盘上
            // 是几十分钟的纯 IO；先采样给出结论，需要精确时用户再切全量。
            confirm: Confirm::Sample,
            confirm_execute: false,
            phase: Phase::Idle,
            scanning: false,
            stopping: false,
            paused: false,
            stage: None,
            stage_detail: String::new(),
            stats: ScanStats::default(),
            feed: VecDeque::new(),
            feed_counts: FeedTally::default(),
            errors: VecDeque::new(),
            stage_done: [0; 4],
            stage_total: [0; 4],
            stage_bytes: [0; 4],
            rate_bps: 0.,
            rate_history: VecDeque::new(),
            last_sample: None,
            scan_started: None,
            scan_elapsed: None,
            groups: Vec::new(),
            gidx: HashMap::new(),
            keep_dirty: false,
            selected: 0,
            focus_file: 0,
            rules: RuleState::default(),
            overrides: HashMap::new(),
            keep: HashSet::new(),
            history: Vec::new(),
            redo: Vec::new(),
            debug_once: false,
            protected: crate::prefs::load_protected(),
            banner: None,
            confirm_clear_index: false,
            ctx_menu: None,
            last_action: None,
            executed: None,
            last_deleted: None,
            similar: false,
            abort: None,
            scan_snapshot: None,
            ever_scanned: false,
            // 启动时就把**磁盘上**的索引现状读进来：缓存页显示的"已索引 / 索引大小"
            // 是索引自己的账，不该等这一轮扫描跑完才有值（否则重启后看起来像被清空了）。
            index_stat: crate::services::index::stat(&default_index_path()),
            devices: Vec::new(),
            media_plans: Vec::new(),
            media_plans_for: Vec::new(),
            thumbs: HashMap::new(),
            dims: HashMap::new(),
            dims_loading: false,
            thumbs_pending: Default::default(),
            job: None,
            _poll: None,
        };
        me.start_polling(cx);
        // 注意：SOLISHADOW_DEMO 只在 `Shell::new` 里处理一次。两处都处理会连着开两次扫描，
        // 第二次把第一次的进度和结果清空，于是出现"进度停在 0/4、结果列表是空的"。
        me
    }
}
