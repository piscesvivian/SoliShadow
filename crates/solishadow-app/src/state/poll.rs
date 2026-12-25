//! 每 80ms 一次的轮询：把后台线程攒下的消息搬进状态。
use std::collections::HashMap;
use std::time::Instant;

use solishadow_core::{FileKind, Stage};
use gpui_kit::base::ScrollbarHandle;
use gpui_kit::*;

use super::*;
use crate::i18n::tf;

/// 文件流水是一条完整清单（视口跟随最后一行），只有攒到 [`FEED_MAX`] 才淘汰。
///
/// 读失败是稀有事件，往往发生在很早的枚举阶段；之后几十万个「唯一」文件
/// 会把上限填满，异常在「错误」页签里就永远看不到了（用户看到的是
/// “扫了 60 万个文件却没有任何错误”）。淘汰时优先丢最老的非异常行。
fn push_feed_row(feed: &mut std::collections::VecDeque<FeedRow>, item: FeedRow) {
    if feed.len() >= FEED_MAX {
        if let Some(ix) = feed.iter().position(|r| r.kind != FileKind::Error) {
            feed.remove(ix);
        } else {
            feed.pop_front();
        }
    }
    feed.push_back(item);
}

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
        self.sync_feed_follow();
    }

    /// 流水视口的「跟随末行」判定：贴底就跟随，往上翻就放手。
    ///
    /// 用 `max_offset()`（内容高 − 视口高）与当前位移算"离底还有多远"：
    /// 虚拟列表不把内容尺寸写回基础句柄，`content_size()` 在这里恒为 0，
    /// 拿它判断会让"跟随"永远为真，滚轮就被每帧的贴底顶回去了。
    /// 位移在 GPUI 里是负值，`max + offset` 贴底时约等于 0。
    /// 两端各留一点余量，避免一次滚动事件把开关抖成反复横跳。
    fn sync_feed_follow(&mut self) {
        let h = &self.progress.feed_scroll;
        let max = h.max_offset().y;
        if max <= px(0.) {
            self.progress.feed_follow = true;
            return;
        }
        let gap = max + h.offset().y;
        if gap > px(40.) {
            self.progress.feed_follow = false;
        } else if gap <= px(12.) {
            self.progress.feed_follow = true;
        }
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
            Msg::Enumerated(stats, devices) => {
                // 枚举一结束就把清单立起来：文件数、候选数、每台设备的并发与介质
                // 都能看了，而此刻一个字节的内容都还没读。
                self.stats = stats;
                self.devices = devices;
            }
            Msg::CandidateGroup {
                size,
                prefix,
                files,
            } => {
                // 前缀阶段的候选组按 (大小, 前缀哈希) 上插：同一桶后来还会带更多
                // 文件再来一次，所以是"就地长大"，不是"再来一组"。
                if files.len() >= 2 {
                    self.upsert_group(size, prefix, files, true);
                    self.keep_dirty = true;
                }
            }
            Msg::Resolved {
                size,
                prefix,
                groups,
            } => {
                // 一个候选组定案：精确组顶替掉占位组。顶替而不是"删掉再追加"，
                // 是为了让用户正在看的那一行原地更新 —— 后面的阶段只是补充证据。
                self.resolve_group(size, prefix, groups);
                self.keep_dirty = true;
            }
            Msg::File(kind, row) => {
                // 计数与窗口分开记：窗口只留最近 100 条，淘汰不能把计数带走。
                self.feed_counts.add(kind);
                if kind == FileKind::Error {
                    if self.errors.len() >= 200 {
                        self.errors.pop_front();
                    }
                    self.errors.push_back(row.clone());
                }
                push_feed_row(&mut self.feed, FeedRow { row, kind });
                // 有新行 = 该贴底了（用户要是正往上翻，render 那侧会因为 follow=false 不动）。
                self.progress.feed_pin = true;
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
                self.banner = Some(tf(
                    "相似图：找到 {} 组（比对了 {} 张图片）",
                    &[&self.sim.groups.len(), &scanned],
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

/// 流式结果的落地：候选组"就地长大"、定案组"就地顶替"。
///
/// 关键约束是**别整表重建**：扫描过程中每来一批消息就把整张结果表换掉，
/// 用户刚点开的组、刚滚动到的位置都会跳，而且百万文件规模下重排本身就很贵。
///
/// 这两个变换不碰 `AppState` 的别的字段，所以能单测（见本文件底部的 tests）。
pub(crate) fn upsert_group(
    groups: &mut Vec<GroupRow>,
    gidx: &mut HashMap<(u64, [u8; 32]), usize>,
    size: u64,
    hash: [u8; 32],
    files: Vec<FileRow>,
    provisional: bool,
) {
    match gidx.get(&(size, hash)).copied() {
        Some(ix) => {
            let g = &mut groups[ix];
            g.files = files;
            g.provisional = provisional;
        }
        None => append_group(
            groups,
            gidx,
            GroupRow {
                hash,
                size,
                files,
                provisional,
            },
        ),
    }
}

fn append_group(
    groups: &mut Vec<GroupRow>,
    gidx: &mut HashMap<(u64, [u8; 32]), usize>,
    g: GroupRow,
) {
    let key = (g.size, g.hash);
    match gidx.get(&key).copied() {
        Some(ix) => groups[ix] = g,
        None => {
            gidx.insert(key, groups.len());
            groups.push(g);
        }
    }
}

/// 用精确组顶替占位组。占位组的位置不变，所以用户正在看的那一行会原地更新。
pub(crate) fn resolve_group(
    groups: &mut Vec<GroupRow>,
    gidx: &mut HashMap<(u64, [u8; 32]), usize>,
    size: u64,
    prefix: [u8; 32],
    incoming: Vec<GroupRow>,
) {
    let key = (size, prefix);
    let slot = gidx.get(&key).copied();
    let mut rest = incoming.into_iter();
    match slot {
        Some(ix) => {
            gidx.remove(&key);
            match rest.next() {
                Some(first) => {
                    let k = (first.size, first.hash);
                    groups[ix] = first;
                    gidx.insert(k, ix);
                    for g in rest {
                        append_group(groups, gidx, g);
                    }
                }
                None => {
                    // 一个精确组都没有：这个占位组全是假候选，让它消失。
                    let last = groups.len() - 1;
                    groups.swap_remove(ix);
                    if ix != last {
                        let moved = &groups[ix];
                        let k = (moved.size, moved.hash);
                        gidx.insert(k, ix);
                    }
                }
            }
        }
        None => {
            for g in rest {
                append_group(groups, gidx, g);
            }
        }
    }
}

impl AppState {
    /// 重建 (大小, 哈希) → 下标。只在 `groups` 的顺序变了之后调用。
    pub(crate) fn reindex(&mut self) {
        self.gidx.clear();
        for (ix, g) in self.groups.iter().enumerate() {
            self.gidx.insert((g.size, g.hash), ix);
        }
    }

    fn upsert_group(&mut self, size: u64, hash: [u8; 32], files: Vec<FileRow>, provisional: bool) {
        upsert_group(
            &mut self.groups,
            &mut self.gidx,
            size,
            hash,
            files,
            provisional,
        );
    }

    fn resolve_group(&mut self, size: u64, prefix: [u8; 32], groups: Vec<GroupRow>) {
        resolve_group(&mut self.groups, &mut self.gidx, size, prefix, groups);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        FEED_MAX, FeedFilter, FeedRow, FeedTally, FileRow, GroupRow, push_feed_row, resolve_group,
        upsert_group,
    };
    use solishadow_core::FileKind;
    use std::collections::{HashMap, VecDeque};
    use std::path::PathBuf;

    fn row(kind: FileKind) -> FeedRow {
        FeedRow {
            row: FileRow::from_path(std::path::PathBuf::from(r"D:\Photos\a.jpg"), 1),
            kind,
        }
    }

    #[test]
    fn feed_keeps_every_row_until_the_cap() {
        let mut feed = VecDeque::new();
        for _ in 0..350 {
            push_feed_row(&mut feed, row(FileKind::Unique));
        }
        assert_eq!(
            feed.len(),
            350,
            "流水是一条完整清单（视口跟随末行），不再只留最近 100 条"
        );
    }

    #[test]
    fn error_rows_survive_the_feed_cap() {
        let mut feed = VecDeque::new();
        push_feed_row(&mut feed, row(FileKind::Error));
        for _ in 0..FEED_MAX {
            push_feed_row(&mut feed, row(FileKind::Unique));
        }
        assert_eq!(feed.len(), FEED_MAX);
        assert_eq!(
            feed.iter().filter(|r| r.kind == FileKind::Error).count(),
            1,
            "错误行不能被后续的普通流水挤掉"
        );
        assert_eq!(
            feed.front().map(|r| r.kind),
            Some(FileKind::Error),
            "到上限后淘汰的是最老的非错误行：错误行原地留在队头，不会跟着滑走"
        );
    }

    #[test]
    fn feed_tally_keeps_the_four_kinds_apart() {
        let mut tally = FeedTally::default();
        for i in 0..350u64 {
            let kind = match i % 4 {
                0 => FileKind::Candidate,
                1 => FileKind::Unique,
                2 => FileKind::SkippedSmall,
                _ => FileKind::Error,
            };
            tally.add(kind);
        }
        // 「唯一」与「跳过」必须分开数：以前两个都记在 skipped 里，
        // 页签上的「跳过」和底部只算设置排除的数就对不上了。
        assert_eq!(tally.candidate, 88);
        assert_eq!(tally.unique, 88);
        assert_eq!(tally.skipped, 87);
        assert_eq!(tally.error, 87);
        assert_eq!(tally.of(FeedFilter::All), 350);
        assert_eq!(tally.of(FeedFilter::Skipped), 87);
    }

    // ── 流式结果的合并语义 ────────────────────────────────────────────
    //
    // 这三个测试守的是"边扫边看"的契约：候选组就地长大、定案组就地顶替、
    // 假候选的占位组要消失，**且任何一步都不能重排整张表**。

    type Idx = HashMap<(u64, [u8; 32]), usize>;

    fn files(names: &[&str]) -> Vec<FileRow> {
        names
            .iter()
            .map(|n| FileRow::from_path(PathBuf::from(n), 100))
            .collect()
    }

    fn group(size: u64, hash: u8, names: &[&str], provisional: bool) -> GroupRow {
        GroupRow {
            hash: [hash; 32],
            size,
            files: files(names),
            provisional,
        }
    }

    #[test]
    fn candidate_group_grows_in_place() {
        let (mut groups, mut gidx): (Vec<GroupRow>, Idx) = (Vec::new(), Idx::new());
        let prefix = [9u8; 32];
        upsert_group(&mut groups, &mut gidx, 100, prefix, files(&["a", "b"]), true);
        // 同一个前缀桶后来带更多文件再来一次
        upsert_group(
            &mut groups,
            &mut gidx,
            100,
            prefix,
            files(&["a", "b", "c", "d"]),
            true,
        );
        assert_eq!(groups.len(), 1, "同一个桶只能占一行");
        assert_eq!(groups[0].files.len(), 4);
        assert!(groups[0].provisional);
        assert_eq!(gidx.len(), 1);
    }

    #[test]
    fn resolve_replaces_placeholder_in_place() {
        let (mut groups, mut gidx): (Vec<GroupRow>, Idx) = (Vec::new(), Idx::new());
        let prefix = [7u8; 32];
        // 先有一行别的组，占位组排第二：定案时第二行必须原地变成精确组
        upsert_group(&mut groups, &mut gidx, 10, [1u8; 32], files(&["x", "y"]), true);
        upsert_group(&mut groups, &mut gidx, 100, prefix, files(&["a", "b", "c"]), true);
        resolve_group(
            &mut groups,
            &mut gidx,
            100,
            prefix,
            vec![
                group(100, 2, &["a", "b"], false),
                group(100, 3, &["c"], false),
            ],
        );
        assert_eq!(groups.len(), 3, "占位组被顶替，多出来的精确组追加");
        assert_eq!(groups[1].hash, [2u8; 32], "位置 1 原地换成了第一个精确组");
        assert!(!groups[1].provisional);
        assert_eq!(groups[2].hash, [3u8; 32]);
        // 索引表要跟着指对：旧键消失、新键可达
        assert!(!gidx.contains_key(&(100, prefix)));
        assert_eq!(gidx.get(&(100, [2u8; 32])), Some(&1));
        assert_eq!(gidx.get(&(100, [3u8; 32])), Some(&2));
    }

    #[test]
    fn false_candidates_drop_the_placeholder() {
        let (mut groups, mut gidx): (Vec<GroupRow>, Idx) = (Vec::new(), Idx::new());
        let (p1, p2) = ([4u8; 32], [5u8; 32]);
        upsert_group(&mut groups, &mut gidx, 100, p2, files(&["a", "b"]), true);
        upsert_group(&mut groups, &mut gidx, 100, p1, files(&["c", "d"]), true);
        // p2 全量哈希后发现是假候选：占位组消失，剩下的那个组不能被带歪
        resolve_group(&mut groups, &mut gidx, 100, p2, vec![]);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].hash, p1);
        assert_eq!(
            gidx.get(&(100, p1)),
            Some(&0),
            "swap_remove 之后被挪过来的那一行下标要是对的"
        );
        assert!(!gidx.contains_key(&(100, p2)));
    }
}
