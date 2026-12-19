//! T1 阶段：把目录树变成"大小 → 文件列表"的桶。
//!
//! 这一层不读内容，只吃元数据。NTFS 上真正的 T0/T1 应该直读 MFT（§8.2），
//! 那是下一个里程碑的事；这里先用 walkdir 保证跨盘（USB / exFAT）可用，
//! 也让整条流水先能端到端跑通。

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::SystemTime;

use walkdir::WalkDir;

use crate::model::{FileEntry, FileKind, ProgressSink};

pub struct Enumerated {
    /// 只保留出现两次以上（含两次）的尺寸桶
    pub buckets: HashMap<u64, Vec<FileEntry>>,
    pub files_seen: u64,
    pub bytes_total: u64,
    pub skipped_small: u64,
    pub unique: u64,
    pub errors: u64,
}

pub fn enumerate(
    roots: &[PathBuf],
    min_size: u64,
    follow_links: bool,
    sink: &dyn ProgressSink,
) -> Enumerated {
    let mut by_size: HashMap<u64, Vec<FileEntry>> = HashMap::new();
    let mut files_seen = 0u64;
    let mut bytes_total = 0u64;
    let mut skipped_small = 0u64;
    let mut errors = 0u64;

    'roots: for root in roots {
        let mut walker = WalkDir::new(root).follow_links(follow_links).into_iter();

        // 不用 filter_map 包一层：闭包里会同时借用 `errors` 与 sink，
        // 而 walker 还握着这些局部变量，借用检查器会直接拒绝。
        loop {
            let next = walker.next();
            let entry = match next {
                None => break,
                Some(Ok(entry)) => entry,
                Some(Err(err)) => {
                    // 权限不足 / 路径消失都只记账，不中断整次扫描。
                    errors += 1;
                    if let Some(p) = err.path() {
                        sink.file(FileKind::Error, p, 0);
                    }
                    continue;
                }
            };

            if !entry.file_type().is_file() {
                continue;
            }
            // 每 512 个文件看一次停止信号：大目录中止要"立刻就停"，不能等走完。
            if files_seen % 512 == 0 && sink.cancelled() {
                break 'roots;
            }
            let md = match entry.metadata() {
                Ok(md) => md,
                Err(_) => {
                    errors += 1;
                    sink.file(FileKind::Error, entry.path(), 0);
                    continue;
                }
            };
            let size = md.len();
            files_seen += 1;
            bytes_total += size;

            if size < min_size || size == 0 {
                skipped_small += 1;
                sink.file(FileKind::SkippedSmall, entry.path(), size);
                continue;
            }

            let mtime = md.modified().ok().or_else(|| created(md.created()));
            by_size.entry(size).or_default().push(FileEntry {
                path: entry.path().to_path_buf(),
                size,
                mtime,
            });
        }
    }

    // 同尺寸只有自己一个文件的，永远不可能是重复，直接排除。
    let mut unique = 0u64;
    by_size.retain(|_, v| {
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

    Enumerated {
        buckets: by_size,
        files_seen,
        bytes_total,
        skipped_small,
        unique,
        errors,
    }
}

fn created(t: std::io::Result<SystemTime>) -> Option<SystemTime> {
    t.ok()
}
