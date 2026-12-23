//! 按介质调度：识别每个扫描位置所在的盘，给出并发数与前缀窗口。
//!
//! 设计文档 §8.5 的表：NVMe 高并发、SATA SSD 中等、HDD / USB 必须降并发
//! （慢盘上"每文件 I/O 次数"比"每次读多少"更重要）。这里只做**探测与策略**，
//! 真正的分设备队列在 [`crate::ladder`] 里按 `RootPlan` 建独立线程池。
//!
//! 前缀窗口为什么整轮统一：T2 的哈希要能互相比，同一个大小桶里 USB 上 16 KB
//! 的指纹不能和 NVMe 上 64 KB 的指纹对齐。`ScanConfig::prefix_len` 是用户选的
//! 全局值（默认 8 KiB）；只有传 0 时才回退到下面按介质给的建议值（慢盘 16 KiB、
//! 快盘 64 KiB），并且仍取所有设备的最小值 —— 只要有一个慢盘，整轮就降档。

use std::path::{Path, PathBuf};

use crate::hash::{PREFIX_LEN, PREFIX_LEN_SLOW};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Media {
    Nvme,
    Ssd,
    Hdd,
    Usb,
    Network,
    #[default]
    Other,
}

impl Media {
    pub fn label(self) -> &'static str {
        match self {
            Media::Nvme => "NVMe",
            Media::Ssd => "SATA SSD",
            Media::Hdd => "HDD",
            Media::Usb => "USB",
            Media::Network => "网络盘",
            Media::Other => "未知介质",
        }
    }

    /// 并发读线程数。数字来自 `docs/scan-perf.md` 的并发扫描（冷读、每档 6000 文件）：
    ///
    /// | 介质 | 1 线程 | 2 | 4 | 8 | 16 |
    /// | --- | --- | --- | --- | --- | --- |
    /// | NVMe | 1.68s | 0.84 | 0.43 | 0.24 | **0.16** |
    /// | 机械盘 | **3.67s** | 5.00 | 6.96 | 8.28 | 9.39 |
    /// | USB 移动盘 | 2.01s | 1.20 | 0.76 | 0.75 | **0.74** |
    ///
    /// 机械盘上并发是**负收益**（16 线程比 1 线程慢 2.6 倍）：寻道惩罚让多个读者
    /// 互相踩。这里曾经给 2，实测 2 线程已经比 1 线程慢 1.4 倍，所以改成 1。
    /// USB 反过来是延迟主导，4 线程就到平台区，再高只是多抢内存。
    pub fn concurrency(self) -> usize {
        match self {
            Media::Nvme => 16,
            Media::Ssd => 8,
            Media::Hdd => 1,
            Media::Usb => 4,
            Media::Network => 4,
            Media::Other => 4,
        }
    }

    /// 按介质给的**建议**前缀窗口，仅在 `ScanConfig::prefix_len == 0` 时生效。
    /// 慢盘上每次 open + 读的固定成本高，字节成本也高（实测
    /// 机械盘 1 线程 64 KiB 窗口要 603 µs/文件，16 KiB 只要 591 µs，
    /// 而 USB 上 64 KiB 比 16 KiB 慢 1.5 倍）。快盘上 64 KiB 只要 20 µs，
    /// 保留它能少做很多次全量读。
    pub fn prefix_len(self) -> usize {
        match self {
            Media::Hdd | Media::Usb | Media::Network => PREFIX_LEN_SLOW,
            _ => PREFIX_LEN,
        }
    }

    /// 慢盘：UI 上提示"先用采样确认跑一轮"。
    pub fn is_slow(self) -> bool {
        matches!(self, Media::Hdd | Media::Usb | Media::Network)
    }
}

/// 一个扫描位置的调度计划。
#[derive(Clone, Debug)]
pub struct RootPlan {
    pub root: PathBuf,
    pub media: Media,
    pub concurrency: usize,
    pub prefix_len: usize,
}

impl RootPlan {
    fn new(root: PathBuf, media: Media) -> Self {
        Self {
            root,
            media,
            concurrency: media.concurrency(),
            prefix_len: media.prefix_len(),
        }
    }
}

/// 一组位置的整体计划；`prefix_len` 是全局统一值（取最小）。
#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub roots: Vec<RootPlan>,
    pub prefix_len: usize,
}

impl Plan {
    /// 位置 → 计划下标：取最长前缀匹配（一个位置可能嵌在另一个位置里面）。
    pub fn index_of(&self, path: &Path) -> usize {
        let mut best = 0usize;
        let mut best_len = 0usize;
        for (ix, r) in self.roots.iter().enumerate() {
            let n = r.root.to_string_lossy().len();
            if path.starts_with(&r.root) && n >= best_len {
                best = ix;
                best_len = n;
            }
        }
        best
    }

    pub fn any_slow(&self) -> bool {
        self.roots.iter().any(|r| r.media.is_slow())
    }
}

pub fn plan(roots: &[PathBuf]) -> Plan {
    let roots: Vec<RootPlan> = roots
        .iter()
        .map(|r| RootPlan::new(r.clone(), detect(r)))
        .collect();
    let prefix_len = roots
        .iter()
        .map(|r| r.prefix_len)
        .min()
        .unwrap_or(PREFIX_LEN);
    Plan { roots, prefix_len }
}

/// 识别路径所在介质的类型。
pub fn detect(path: &Path) -> Media {
    #[cfg(windows)]
    {
        win::detect(path)
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Media::Other
    }
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::ffi::{OsStr, c_void};
    use std::os::windows::ffi::OsStrExt;

    type Handle = *mut c_void;
    const INVALID: Handle = -1isize as Handle;
    const OPEN_EXISTING: u32 = 3;
    const FILE_SHARE_ALL: u32 = 7;
    const IOCTL_STORAGE_QUERY_PROPERTY: u32 = 0x002D_1400;
    const STORAGE_DEVICE_SEEK_PENALTY_PROPERTY: u32 = 7;
    const STORAGE_DEVICE_PROPERTY: u32 = 0;
    /// `STORAGE_BUS_TYPE`：USB 与 NVMe。移动硬盘常报 `DRIVE_FIXED`，
    /// 只看 `GetDriveTypeW` 会把 USB 机械盘当成内置 SATA SSD。
    const BUS_TYPE_USB: u8 = 7;
    const BUS_TYPE_NVME: u8 = 17;

    #[repr(C)]
    struct StoragePropertyQuery {
        property_id: u32,
        query_type: u32,
        extra: [u8; 1],
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateFileW(
            name: *const u16,
            access: u32,
            share: u32,
            sa: *mut c_void,
            disposition: u32,
            flags: u32,
            template: *mut c_void,
        ) -> Handle;
        fn CloseHandle(h: Handle) -> i32;
        fn DeviceIoControl(
            h: Handle,
            code: u32,
            in_buf: *mut c_void,
            in_size: u32,
            out_buf: *mut c_void,
            out_size: u32,
            bytes: *mut u32,
            overlapped: *mut c_void,
        ) -> i32;
        fn GetDriveTypeW(root: *const u16) -> u32;
        fn GetVolumePathNameW(path: *const u16, out: *mut u16, len: u32) -> i32;
    }

    fn wide(s: &OsStr) -> Vec<u16> {
        s.encode_wide().chain(std::iter::once(0)).collect()
    }

    fn volume_root(path: &Path) -> Option<String> {
        let p = wide(path.as_os_str());
        let mut buf = [0u16; 260];
        if unsafe { GetVolumePathNameW(p.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) } == 0 {
            return None;
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..end]))
    }

    fn open_device(root: &str) -> Option<Handle> {
        let trimmed = root.trim_end_matches('\\');
        let dev = format!("\\\\.\\{trimmed}");
        let w = wide(OsStr::new(&dev));
        let h = unsafe {
            CreateFileW(
                w.as_ptr(),
                0,
                FILE_SHARE_ALL,
                std::ptr::null_mut(),
                OPEN_EXISTING,
                0,
                std::ptr::null_mut(),
            )
        };
        (h != INVALID).then_some(h)
    }

    /// 一次 IOCTL_STORAGE_QUERY_PROPERTY，返回输出缓冲。
    ///
    /// 缓冲给足 1024 字节：描述符里的字段都落在前几十字节，但驱动会在缓冲小于
    /// `Size` 时直接失败，32 字节实测拿不到 `STORAGE_DEVICE_DESCRIPTOR`。
    fn query(h: Handle, property_id: u32) -> Option<Vec<u8>> {
        let mut q = StoragePropertyQuery {
            property_id,
            query_type: 0, // PropertyStandardQuery
            extra: [0],
        };
        let mut out = vec![0u8; 1024];
        let mut bytes: u32 = 0;
        let ok = unsafe {
            DeviceIoControl(
                h,
                IOCTL_STORAGE_QUERY_PROPERTY,
                &mut q as *mut _ as *mut c_void,
                std::mem::size_of::<StoragePropertyQuery>() as u32,
                out.as_mut_ptr() as *mut c_void,
                out.len() as u32,
                &mut bytes,
                std::ptr::null_mut(),
            )
        };
        (ok != 0 && bytes >= 12).then_some(out)
    }

    pub fn detect(path: &Path) -> Media {
        let Some(root) = volume_root(path) else {
            return Media::Other;
        };
        let w = wide(OsStr::new(&root));
        match unsafe { GetDriveTypeW(w.as_ptr()) } {
            2 => Media::Usb,     // DRIVE_REMOVABLE
            4 => Media::Network, // DRIVE_REMOTE
            3 => {
                // 固定盘。移动硬盘（USB 桥）也常把自己报成 DRIVE_FIXED，只看 DriveType
                // 会把 4 TB 的 USB 机械盘当成内置 SATA SSD：并发 8、前缀 64 KiB，
                // 在一个 22 ms/次 open 的盘上直接把吞吐拖到 1 MB/s。
                //
                // 所以先读 `STORAGE_DEVICE_DESCRIPTOR.BusType`（偏移 28，1 字节）。
                // USB 上再问一次寻道惩罚，用来区分"USB 机械盘"和"USB SSD"。
                let Some(h) = open_device(&root) else {
                    return Media::Ssd;
                };
                let bus = query(h, STORAGE_DEVICE_PROPERTY).map(|b| b[28]);
                // DEVICE_SEEK_PENALTY_DESCRIPTOR: Version, Size, IncursSeekPenalty
                let seek = query(h, STORAGE_DEVICE_SEEK_PENALTY_PROPERTY).map(|b| b[8]);
                let media = match (bus, seek) {
                    // USB 一律按 USB 处理，**不再**因为"寻道惩罚 = 0"就当 SSD：
                    // 实测 WD My Passport（USB 机械盘）报 IncursSeekPenalty=0，
                    // 改造前因此拿到并发 8 + 64 KiB 窗口，比按 USB 处理慢一倍。
                    // USB 上真正的瓶颈是桥接延迟，不是介质，也不是寻道。
                    (Some(BUS_TYPE_USB), _) => Media::Usb,
                    (Some(BUS_TYPE_NVME), _) => Media::Nvme,
                    (_, Some(1)) => Media::Hdd,
                    _ => Media::Ssd,
                };
                unsafe { CloseHandle(h) };
                media
            }
            _ => Media::Other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_media_uses_smaller_prefix_and_less_concurrency() {
        assert_eq!(Media::Usb.prefix_len(), PREFIX_LEN_SLOW);
        assert_eq!(Media::Nvme.prefix_len(), PREFIX_LEN);
        assert!(Media::Usb.concurrency() < Media::Ssd.concurrency());
        assert!(Media::Hdd.concurrency() < Media::Nvme.concurrency());
        assert!(Media::Hdd.is_slow() && !Media::Nvme.is_slow());
        // 机械盘上并发是负收益（实测 16 线程慢 2.6 倍），只能 1。
        assert_eq!(Media::Hdd.concurrency(), 1);
    }

    #[test]
    fn plan_uses_smallest_prefix_window() {
        let plan = plan(&[PathBuf::from("C:\\a")]);
        assert_eq!(plan.roots.len(), 1);
        // 本机 C: 是固定盘（NVMe / SSD / HDD），窗口都是 64 KiB。
        assert_eq!(plan.prefix_len, PREFIX_LEN);
        // 最长前缀匹配：嵌套位置取更深的那个。
        let nested = Plan {
            roots: vec![
                RootPlan::new(PathBuf::from("C:\\"), Media::Nvme),
                RootPlan::new(PathBuf::from("C:\\photos"), Media::Usb),
            ],
            prefix_len: PREFIX_LEN_SLOW,
        };
        assert_eq!(nested.index_of(Path::new("C:\\photos\\a.jpg")), 1);
        assert_eq!(nested.index_of(Path::new("C:\\other\\a.jpg")), 0);
        assert!(nested.any_slow());
    }
}
