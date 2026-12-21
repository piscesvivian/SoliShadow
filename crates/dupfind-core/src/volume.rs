//! NTFS 活卷直读：把 `$MFT` 扫描交给 `ntfs-reader`，拿不到卷句柄时由调用方回退目录遍历。
//!
//! 设计文档 §8.2：NTFS 上直读 MFT 是规模问题的正解。这里不再手写 kernel32 FFI：
//! [`ntfs_reader`] 负责打开卷、读 boot sector、按数据运行读 `$MFT`（含碎片）、
//! 解析属性、拼路径、枚举硬链接，并直接给出大小与时间戳。
//!
//! ## 选型（2026-12-20）
//!
//! | crate | 维护 | 许可 | 活卷 | 文件号/父号/名字/大小/时间 | 增量 USN | 备注 |
//! |---|---|---|---|---|---|---|
//! | `ntfs-reader` 0.6 | 2026-10，活跃 | MIT/Apache | **是**（管理员） | 是 | 是（Journal） | 选中；`MftScan` 分块，几 MiB |
//! | `mft` 0.11 | 2026-12，活跃 | MIT/Apache | 否 | 是（解析 `$MFT` 流） | 否（只解析导出的 `$J`） | 需先导出连续 `$MFT` |
//! | `ntfs-core` 0.10 | 2026-11，较新 | Apache-2.0 | 否（任意 `Read+Seek`） | 是 | 仅解码 `$J` | 纯 Rust 无 unsafe，但卷层要自己写 |
//! | `ntfs` 0.4 | 最后发布 2023 | Apache-2.0 | 否（块设备） | 是 | 否 | 文件系统级读取，无 Windows 卷 |
//!
//! ## 免管理员读原始 `$MFT` 不可行
//!
//! 实测（非管理员）：`CreateFileW(\\.\C:, 0)` 与 `FILE_READ_ATTRIBUTES` 能打开句柄，
//! 但 `FSCTL_ENUM_USN_DATA` 返回 `ERROR_INVALID_FUNCTION`；`File::open`（`GENERIC_READ`）
//! 直接拒绝访问。内存映射同样要先拿到有读权限的卷句柄，绕不过 ACL。
//! 所以直读的成功路径必须以管理员运行；拿不到就返回 `None`，由调用方回退目录遍历。
//!
//! 平台：仅 Windows（依赖按 target 引入）。其他平台返回 `None`。

use std::path::{Component, Path, PathBuf, Prefix};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::enumerate::{Collector, EnumMethod, Enumerated};
use crate::model::{ProgressSink, Stage};

/// 重解析点（符号链接 / 挂载点）：目录遍历在 `follow_links=false` 时不会把它们当文件，
/// 这里也要跳过，两边口径才一致。
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0000_0400;

/// 卷的两种表示：设备路径用于打开卷，盘符用于把 MFT 里的路径还原成普通 Win32 路径。
struct VolumePath {
    device: PathBuf,
    drive: String,
}

fn volume_path(root: &Path) -> Option<VolumePath> {
    let first = root.components().next()?;
    let Component::Prefix(prefix) = first else {
        return None;
    };
    let letter = match prefix.kind() {
        Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => letter,
        // UNC / 设备命名空间没有 MFT 可读：交给目录遍历。
        _ => return None,
    };
    let drive = format!("{}:", letter as char);
    Some(VolumePath {
        device: PathBuf::from(format!("\\\\.\\{drive}")),
        drive,
    })
}

/// `\\.\C:\dir\file` → `C:\dir\file`。
fn to_win_path(vol: &VolumePath, path: &Path) -> Option<PathBuf> {
    let prefix = format!("{}\\", vol.device.to_string_lossy());
    let s = path.to_string_lossy();
    let rest = s.strip_prefix(&prefix)?;
    if rest.is_empty() {
        return None;
    }
    Some(PathBuf::from(format!("{}\\{rest}", vol.drive)))
}

fn under_root(path: &Path, root: &Path) -> bool {
    let p = path.to_string_lossy().to_lowercase();
    let r = root.to_string_lossy().trim_end_matches('\\').to_lowercase();
    p == r || p.starts_with(&format!("{r}\\"))
}

/// 把 `OffsetDateTime` 换成 `SystemTime`；负时间（NTFS 允许）当作未知。
fn modified_time(info: &SystemTimeHolder) -> Option<SystemTime> {
    let secs = info.secs;
    if secs < 0 {
        return None;
    }
    Some(UNIX_EPOCH + Duration::new(secs as u64, info.nanos))
}

/// 只保留时间戳的两个字段，避免把 `time` 变成公开依赖。
struct SystemTimeHolder {
    secs: i64,
    nanos: u32,
}

#[cfg(windows)]
pub fn enumerate_mft(
    root: &Path,
    min_size: u64,
    images_only: bool,
    collect_images: bool,
    sink: &dyn ProgressSink,
) -> Option<Enumerated> {
    use ntfs_reader::{DefaultPathCache, FileInfo, MftScan, Volume};

    let vol = volume_path(root)?;
    // 只有"扫描根就是卷根"时才直读 MFT。
    //
    // 直读的代价与本卷 MFT 记录总数成正比，与用户选中的目录无关：在 4 TB 移动硬盘上
    // 整卷 110 万条记录要读 160 s（实测），而同一层 3.5 万个文件的目录遍历不到 1 s。
    // 选中子目录时遍历的代价只跟这个子目录有关，直读反而把整卷扛在肩上，所以这里放弃直读，
    // 由调用方回退目录遍历。
    let is_volume_root = {
        let mut it = root.components();
        matches!(it.next(), Some(Component::Prefix(_)))
            && matches!(it.next(), Some(Component::RootDir))
            && it.next().is_none()
    };
    if !is_volume_root {
        return None;
    }
    // `Volume::new` 打开原始卷：非管理员返回 AccessDenied，非 NTFS 返回解析错误。
    // 两者都不是"错误"，而是回退信号。
    let volume = match Volume::new(&vol.device) {
        Ok(v) => v,
        Err(_) => return None,
    };
    let mut scan = match MftScan::new(volume) {
        Ok(s) => s,
        Err(_) => return None,
    };
    let mut cache = DefaultPathCache::new();
    let mut c = Collector::new(sink, min_size, images_only, collect_images);
    let mut looked = 0u64;

    'chunks: loop {
        if sink.cancelled() {
            break;
        }
        while sink.paused() && !sink.cancelled() {
            std::thread::sleep(Duration::from_millis(20));
        }
        let chunk = match scan.next_chunk() {
            Ok(Some(chunk)) => chunk,
            Ok(None) => break,
            // 读卷中途失败：宁可回退遍历，也不交一份残缺结果。
            Err(_) => return None,
        };
        let records = chunk.records();
        looked += records.end.saturating_sub(records.start);

        for file in chunk.files() {
            if sink.cancelled() {
                break 'chunks;
            }
            while sink.paused() && !sink.cancelled() {
                std::thread::sleep(Duration::from_millis(20));
            }
            if file.is_directory() || file.is_deleted() {
                continue;
            }
            let info = FileInfo::with_cache(&file, &mut cache);
            if info.file_attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                continue;
            }
            let mtime = info.modified.and_then(|t| {
                modified_time(&SystemTimeHolder {
                    secs: t.unix_timestamp(),
                    nanos: t.nanosecond(),
                })
            });

            // 硬链接在 MFT 里是一条记录、多个 $FILE_NAME；目录遍历会把每个名字都列成一条
            // 目录项。`hard_links()` 与 FindFirstFileNameW 口径一致（排除 DOS 8.3 别名），
            // 逐个解析成完整路径才不会比遍历少条目。
            let links: Vec<_> = file.hard_links().collect();
            let mut paths: Vec<PathBuf> = Vec::new();
            if links.len() > 1 {
                for link in &links {
                    if let Some(path) = chunk.resolve_path(link, &mut cache) {
                        paths.push(path);
                    }
                }
            } else if let Some(path) = info.path.clone() {
                paths.push(path);
            }

            for path in paths {
                let Some(path) = to_win_path(&vol, &path) else {
                    continue;
                };
                if under_root(&path, root) {
                    c.file(path, info.size, mtime);
                }
            }
        }
        sink.progress(Stage::Enumerate, looked, 0, 0);
    }

    let mut out = c.finish();
    out.method = EnumMethod::Mft;
    Some(out)
}

#[cfg(not(windows))]
pub fn enumerate_mft(
    _root: &Path,
    _min_size: u64,
    _images_only: bool,
    _collect_images: bool,
    _sink: &dyn ProgressSink,
) -> Option<Enumerated> {
    None
}

#[cfg(test)]
mod tests {
    use super::{VolumePath, to_win_path, under_root, volume_path};
    use std::path::{Path, PathBuf};

    fn vol() -> VolumePath {
        VolumePath {
            device: PathBuf::from(r"\\.\C:"),
            drive: "C:".to_string(),
        }
    }

    #[test]
    fn maps_mft_paths_back_to_win32() {
        assert_eq!(
            to_win_path(&vol(), Path::new(r"\\.\C:\Users\a b\c.jpg")),
            Some(PathBuf::from(r"C:\Users\a b\c.jpg"))
        );
        // 设备路径本身不是文件；其他卷的路径原样拒绝。
        assert!(to_win_path(&vol(), Path::new(r"\\.\C:")).is_none());
        assert!(to_win_path(&vol(), Path::new(r"\\.\D:\x.jpg")).is_none());
    }

    #[test]
    fn filters_to_scan_root() {
        let root = Path::new(r"C:\Users\me\Photos");
        assert!(under_root(Path::new(r"C:\Users\me\Photos\a.jpg"), root));
        assert!(under_root(Path::new(r"c:\users\me\photos\sub\b.jpg"), root));
        // 前缀相同但不是同一层目录，不能算在根下。
        assert!(!under_root(Path::new(r"C:\Users\me\Photos2\a.jpg"), root));
        assert!(!under_root(Path::new(r"C:\Users\me\a.jpg"), root));
    }

    #[test]
    fn derives_volume_from_drive_root() {
        let v = volume_path(Path::new(r"C:\Users")).unwrap();
        assert_eq!(v.device, PathBuf::from(r"\\.\C:"));
        assert_eq!(v.drive, "C:");
        // UNC 不读 MFT。
        assert!(volume_path(Path::new(r"\\server\share\dir")).is_none());
    }
}
