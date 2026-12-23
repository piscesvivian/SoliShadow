//! 介质识别的原始观测值：**不经过产品的判定逻辑**，直接把 Win32 回答的东西打出来。
//!
//! 存在的理由：`device.rs` 的分类是"BusType + 寻道惩罚"两问的组合。当某块盘
//! 被分错（比如 USB 桥接的移动硬盘被当成 SATA SSD，并发给到 8），只看
//! `Media` 这一个结论是查不出原因的 —— 必须能看到这两问到底返回了什么。

#[cfg(windows)]
pub fn dump(path: &std::path::Path) -> Vec<(String, String)> {
    use std::ffi::{OsStr, c_void};
    use std::os::windows::ffi::OsStrExt;

    type Handle = *mut c_void;
    const INVALID: Handle = -1isize as Handle;
    const OPEN_EXISTING: u32 = 3;
    const FILE_SHARE_ALL: u32 = 7;
    const IOCTL_STORAGE_QUERY_PROPERTY: u32 = 0x002D_1400;
    const STORAGE_DEVICE_PROPERTY: u32 = 0;
    const STORAGE_DEVICE_SEEK_PENALTY_PROPERTY: u32 = 7;

    #[repr(C)]
    struct Query {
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
        fn GetVolumePathNameW(path: *const u16, out: *mut u16, len: u32) -> i32;
        fn GetDriveTypeW(root: *const u16) -> u32;
    }

    fn wide(s: &OsStr) -> Vec<u16> {
        s.encode_wide().chain(std::iter::once(0)).collect()
    }

    fn query(h: Handle, property: u32) -> Option<Vec<u8>> {
        let mut q = Query {
            property_id: property,
            query_type: 0,
            extra: [0],
        };
        let mut out = vec![0u8; 1024];
        let mut bytes = 0u32;
        let ok = unsafe {
            DeviceIoControl(
                h,
                IOCTL_STORAGE_QUERY_PROPERTY,
                &mut q as *mut _ as *mut c_void,
                std::mem::size_of::<Query>() as u32,
                out.as_mut_ptr() as *mut c_void,
                out.len() as u32,
                &mut bytes,
                std::ptr::null_mut(),
            )
        };
        (ok != 0).then_some(out)
    }

    let mut rows = Vec::new();
    let p = wide(path.as_os_str());
    let mut buf = [0u16; 260];
    if unsafe { GetVolumePathNameW(p.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) } == 0 {
        rows.push(("卷".into(), "GetVolumePathNameW 失败".into()));
        return rows;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let root = String::from_utf16_lossy(&buf[..end]);
    rows.push(("卷根".into(), root.clone()));

    let w = wide(OsStr::new(&root));
    let drive_type = unsafe { GetDriveTypeW(w.as_ptr()) };
    rows.push((
        "DriveType".into(),
        match drive_type {
            2 => "2 REMOVABLE".into(),
            3 => "3 FIXED".into(),
            4 => "4 REMOTE".into(),
            n => format!("{n}"),
        },
    ));

    let dev = format!("\\\\.\\{}", root.trim_end_matches('\\'));
    let dw = wide(OsStr::new(&dev));
    let h = unsafe {
        CreateFileW(
            dw.as_ptr(),
            0,
            FILE_SHARE_ALL,
            std::ptr::null_mut(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        )
    };
    if h == INVALID {
        rows.push(("卷句柄".into(), format!("打开失败（{dev}）")));
        return rows;
    }

    const BUS: [&str; 18] = [
        "unknown", "scsi", "atapi", "ata", "1394", "ssa", "fibre", "usb", "raid", "iscsi", "sas",
        "sata", "sd", "mmc", "virtual", "filebackedvirtual", "spaces", "nvme",
    ];
    match query(h, STORAGE_DEVICE_PROPERTY) {
        Some(b) if b.len() > 28 => {
            let bus = b[28];
            rows.push((
                "BusType".into(),
                format!(
                    "{bus} {}",
                    BUS.get(bus as usize).copied().unwrap_or("?")
                ),
            ));
            let removable = b[8];
            rows.push(("RemovableMedia".into(), format!("{removable}")));
        }
        _ => rows.push(("BusType".into(), "IOCTL 失败".into())),
    }
    match query(h, STORAGE_DEVICE_SEEK_PENALTY_PROPERTY) {
        Some(b) if b.len() > 8 => {
            rows.push(("IncursSeekPenalty".into(), format!("{}", b[8])));
        }
        _ => rows.push(("IncursSeekPenalty".into(), "IOCTL 不支持".into())),
    }
    unsafe { CloseHandle(h) };
    rows
}

#[cfg(not(windows))]
pub fn dump(_path: &std::path::Path) -> Vec<(String, String)> {
    vec![("平台".into(), "仅 Windows 提供原始观测".into())]
}
