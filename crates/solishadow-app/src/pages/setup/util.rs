//! 位置行与预计开销共用的介质表：名字、名义速率、千分位。

pub(super) fn media_label(media: solishadow_core::Media) -> &'static str {
    match media {
        solishadow_core::Media::Usb => "USB 2.0",
        m => m.label(),
    }
}

/// 预计开销里那一行的标题：`NVMe 耗时` / `USB 2.0 耗时`。
pub(super) fn media_title(media: solishadow_core::Media) -> &'static str {
    match media {
        solishadow_core::Media::Nvme => "NVMe 耗时",
        solishadow_core::Media::Ssd => "SATA SSD 耗时",
        solishadow_core::Media::Hdd => "HDD 耗时",
        solishadow_core::Media::Usb => "USB 2.0 耗时",
        solishadow_core::Media::Network => "网络盘耗时",
        solishadow_core::Media::Other => "介质耗时",
    }
}

/// 按介质给名义读取速度（B/s）。位置行与预计开销共用同一张表，避免两处报不同的数。
pub(super) fn media_rate(media: solishadow_core::Media) -> f64 {
    match media {
        solishadow_core::Media::Nvme => 4.2e9,
        solishadow_core::Media::Ssd => 5.5e8,
        solishadow_core::Media::Hdd => 1.5e8,
        solishadow_core::Media::Usb => 3.2e7,
        solishadow_core::Media::Network => 1.0e8,
        solishadow_core::Media::Other => 5.0e8,
    }
}

/// 位置行里的“读取约 …”，与原型同样写作 `4.2 GB/s` / `32 MB/s`。
pub(super) fn media_rate_label(media: solishadow_core::Media) -> String {
    let rate = media_rate(media);
    if rate >= 1.0e9 {
        format!("{:.1} GB/s", rate / 1.0e9)
    } else {
        format!("{} MB/s", (rate / 1.0e6).round() as u64)
    }
}

/// 千分位：原型里文件数写作 `620,809`。
pub(super) fn group_digits(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}
