//! T1 阶段：把目录树变成"大小 → 文件列表"的桶。
//!
//! 这一层不读内容，只吃元数据。NTFS 卷上优先直读 MFT（见 [`crate::volume`]），
//! 拿不到卷句柄（非管理员 / 非 NTFS / 网络盘）时回退到这里的目录遍历。
//!
//! 两条枚举路径必须用同一套过滤与计数，否则"为什么直读少了两百个文件"会成为
//! 无法解释的差异。所以过滤逻辑集中在 [`Collector`]，两边都只负责"交出一个文件"。

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::SystemTime;

use walkdir::WalkDir;

use crate::model::{FileEntry, FileKind, ProgressSink, Stage, is_image_path};

/// 枚举走了哪条路。界面与报告都要说明"这批数字是怎么来的"。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EnumMethod {
    /// 并行目录遍历（通用回退）
    #[default]
    Walk,
    /// NTFS 直读 MFT（`ntfs-reader` 扫 `$MFT`）
    Mft,
}

impl EnumMethod {
    pub fn label(self) -> &'static str {
        match self {
            EnumMethod::Walk => "目录遍历",
            EnumMethod::Mft => "NTFS 直读",
        }
    }
}

pub struct Enumerated {
    /// 只保留出现两次以上（含两次）的尺寸桶
    pub buckets: HashMap<u64, Vec<FileEntry>>,
    /// 需要做相似图比对时的全部图片（不受"同尺寸"淘汰影响）。
    pub images: Vec<FileEntry>,
    pub files_seen: u64,
    pub bytes_total: u64,
    pub skipped_small: u64,
    pub skipped_nonimage: u64,
    pub unique: u64,
    pub errors: u64,
    pub method: EnumMethod,
}

impl Enumerated {
    pub(crate) fn empty() -> Self {
        Self {
            buckets: HashMap::new(),
            images: Vec::new(),
            files_seen: 0,
            bytes_total: 0,
            skipped_small: 0,
            skipped_nonimage: 0,
            unique: 0,
            errors: 0,
            method: EnumMethod::Walk,
        }
    }

    /// 合并多个根的枚举结果（MFT 按卷逐根枚举，最后合成一份）。
    pub(crate) fn merge(&mut self, other: Enumerated) {
        for (size, files) in other.buckets {
            self.buckets.entry(size).or_default().extend(files);
        }
        self.images.extend(other.images);
        self.files_seen += other.files_seen;
        self.bytes_total += other.bytes_total;
        self.skipped_small += other.skipped_small;
        self.skipped_nonimage += other.skipped_nonimage;
        self.unique += other.unique;
        self.errors += other.errors;
        if other.method == EnumMethod::Mft {
            self.method = EnumMethod::Mft;
        }
    }

    /// 淘汰"同尺寸无对手"的桶。
    ///
    /// 必须等**所有位置合并之后**才做：两个位置各有一份同尺寸文件时，
    /// 分别在各自位置里看都是"唯一"，合起来才是重复。
    pub(crate) fn finalize(&mut self, sink: &dyn ProgressSink) {
        let mut unique = 0u64;
        self.buckets.retain(|_, v| {
            if v.len() < 2 {
                unique += 1;
                for f in v.iter() {
                    sink.file(FileKind::Unique, &f.path, f.size);
                }
                false
            } else {
                true
            }
        });
        self.unique = unique;
        sink.progress(Stage::Enumerate, self.files_seen, self.files_seen, 0);
    }
}

/// 两条枚举路径共用的收集器：过滤、计数、进度、淘汰单例。
pub(crate) struct Collector<'a> {
    sink: &'a dyn ProgressSink,
    min_size: u64,
    images_only: bool,
    collect_images: bool,
    by_size: HashMap<u64, Vec<FileEntry>>,
    images: Vec<FileEntry>,
    files_seen: u64,
    bytes_total: u64,
    skipped_small: u64,
    skipped_nonimage: u64,
    errors: u64,
}

impl<'a> Collector<'a> {
    pub(crate) fn new(
        sink: &'a dyn ProgressSink,
        min_size: u64,
        images_only: bool,
        collect_images: bool,
    ) -> Self {
        Self {
            sink,
            min_size,
            images_only,
            collect_images,
            by_size: HashMap::new(),
            images: Vec::new(),
            files_seen: 0,
            bytes_total: 0,
            skipped_small: 0,
            skipped_nonimage: 0,
            errors: 0,
        }
    }

    /// 收一个文件。大小过滤、图片过滤、计数都在这里，两个调用方不必重复。
    pub(crate) fn file(&mut self, path: PathBuf, size: u64, mtime: Option<SystemTime>) {
        self.files_seen += 1;
        self.bytes_total += size;
        // 每 512 个文件报一次：大目录里"看得见在动"，又不至于把 channel 灌满。
        if self.files_seen % 512 == 0 {
            self.sink.progress(Stage::Enumerate, self.files_seen, 0, 0);
        }
        if size < self.min_size || size == 0 {
            self.skipped_small += 1;
            self.sink.file(FileKind::SkippedSmall, &path, size);
            return;
        }
        let image = is_image_path(&path);
        if self.images_only && !image {
            self.skipped_nonimage += 1;
            // 也要报一条流水：底部汇总把「低于阈值」和「非图片」都算进"按设置排除"，
            // 流水里只出现前者的话，两个数看起来就永远对不上（30,680 条 vs 排除 4,718）。
            self.sink.file(FileKind::SkippedSmall, &path, size);
            return;
        }
        let entry = FileEntry { path, size, mtime };
        if self.collect_images && image {
            self.images.push(entry.clone());
        }
        self.by_size.entry(size).or_default().push(entry);
    }

    pub(crate) fn error(&mut self, path: &std::path::Path) {
        self.errors += 1;
        self.sink.file(FileKind::Error, path, 0);
    }

    /// 收尾：把累积结果交出去。单例淘汰在 [`Enumerated::finalize`] 里做，
    /// 因为多位置扫描必须"先合并、后淘汰"。
    pub(crate) fn finish(self) -> Enumerated {
        Enumerated {
            buckets: self.by_size,
            images: self.images,
            files_seen: self.files_seen,
            bytes_total: self.bytes_total,
            skipped_small: self.skipped_small,
            skipped_nonimage: self.skipped_nonimage,
            unique: 0,
            errors: self.errors,
            method: EnumMethod::Walk,
        }
    }
}

pub fn enumerate(
    roots: &[PathBuf],
    min_size: u64,
    images_only: bool,
    collect_images: bool,
    follow_links: bool,
    sink: &dyn ProgressSink,
) -> Enumerated {
    let mut en = enumerate_raw(roots, min_size, images_only, collect_images, follow_links, sink);
    en.finalize(sink);
    en
}

/// 不做单例淘汰的枚举：多位置扫描要合并后再淘汰，才能跨位置配对。
pub(crate) fn enumerate_raw(
    roots: &[PathBuf],
    min_size: u64,
    images_only: bool,
    collect_images: bool,
    follow_links: bool,
    sink: &dyn ProgressSink,
) -> Enumerated {
    let mut c = Collector::new(sink, min_size, images_only, collect_images);

    'roots: for root in roots {
        let mut walker = WalkDir::new(root).follow_links(follow_links).into_iter();

        // 不用 filter_map 包一层：闭包里会同时借用计数与 sink，
        // 而 walker 还握着这些局部变量，借用检查器会直接拒绝。
        loop {
            let next = walker.next();
            let entry = match next {
                None => break,
                Some(Ok(entry)) => entry,
                Some(Err(err)) => {
                    // 权限不足 / 路径消失都只记账，不中断整次扫描。
                    if let Some(p) = err.path() {
                        c.error(p);
                    } else {
                        c.error(std::path::Path::new(""));
                    }
                    continue;
                }
            };

            if !entry.file_type().is_file() {
                continue;
            }
            // 暂停在文件粒度上生效：已枚举的文件保留，继续时接着走。
            while sink.paused() && !sink.cancelled() {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            // 每 512 个文件看一次停止信号：大目录中止要"立刻就停"，不能等走完。
            if c.files_seen % 512 == 0 && sink.cancelled() {
                break 'roots;
            }
            let md = match entry.metadata() {
                Ok(md) => md,
                Err(_) => {
                    c.error(entry.path());
                    continue;
                }
            };
            let mtime = md.modified().ok().or_else(|| created(md.created()));
            c.file(entry.path().to_path_buf(), md.len(), mtime);
        }
    }

    c.finish()
}

fn created(t: std::io::Result<SystemTime>) -> Option<SystemTime> {
    t.ok()
}
