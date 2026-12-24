//! 验收 / 截图专用的示例数据：与原型同一组数字，不碰真实磁盘。
use std::path::PathBuf;
use std::time::Duration;

use solishadow_core::{Confirm, ScanStats};

use super::*;

impl AppState {
    pub fn seed_setup_demo(&mut self) {
        use solishadow_core::device::RootPlan;
        use solishadow_core::{DeviceStat, Media};
        let nvme = PathBuf::from(r"D:\Photos");
        let usb = PathBuf::from(r"E:\备份");
        self.roots = vec![nvme.clone(), usb.clone()];
        // 原型第一行是保护态（锁高亮 +「保护中」+ 图标框主色），这里同构，
        // 否则叠图会在那一行整片错位。
        self.protected.insert(nvme.clone());
        self.devices = vec![
            DeviceStat {
                root: nvme.clone(),
                media: Media::Nvme,
                concurrency: 16,
                files: 412_309,
                bytes: 0,
                read: 0,
            },
            DeviceStat {
                root: usb.clone(),
                media: Media::Usb,
                concurrency: 1,
                files: 208_500,
                bytes: 0,
                read: 0,
            },
        ];
        // 介质计划直接灌缓存：本机不一定有 D: / E:，不能为了一张验收图去撞存储 IOCTL。
        self.media_plans = vec![
            RootPlan {
                root: nvme,
                media: Media::Nvme,
                concurrency: 16,
                prefix_len: 64 * 1024,
            },
            RootPlan {
                root: usb,
                media: Media::Usb,
                concurrency: 1,
                prefix_len: 32 * 1024,
            },
        ];
        self.media_plans_for = self.roots.clone();
        self.ever_scanned = true;
        // 与原型同一组数：173,204 个候选 × 8 KiB 采样窗口 ≈ 1.4 GB 前缀读取。
        self.stats = ScanStats {
            files_seen: 620_809,
            candidates: 173_204,
            prefix_len: solishadow_core::PREFIX_LEN_SAMPLE as u64,
            prefix_bytes: 1_418_887_168,
            full_bytes: 22_979_441_510,
            ..ScanStats::default()
        };
        self.confirm = Confirm::Full;
        self.banner = None;
        self.executed = None;
    }

    /// 验收 / 截图专用：进度页停在「全量校验」，数字与原型同一组。
    ///
    /// `SOLISHADOW_DEMO_PROGRESS=1` 时调用；只灌状态，不起扫描线程、不碰真实磁盘。
    pub fn seed_progress_demo(&mut self) {
        use solishadow_core::{DeviceStat, Media};
        let nvme = PathBuf::from(r"D:\Photos");
        let usb = PathBuf::from(r"E:\备份");
        self.roots = vec![nvme.clone(), usb.clone()];
        self.devices = vec![
            DeviceStat {
                root: nvme,
                media: Media::Nvme,
                concurrency: 16,
                files: 412_309,
                bytes: 0,
                read: 0,
            },
            DeviceStat {
                root: usb,
                media: Media::Usb,
                concurrency: 1,
                files: 208_500,
                bytes: 0,
                read: 0,
            },
        ];
        self.stats = ScanStats {
            files_seen: 620_809,
            candidates: 173_204,
            prefix_len: solishadow_core::PREFIX_LEN_SAMPLE as u64,
            prefix_bytes: 1_418_887_168,
            full_bytes: 12_100_000_000,
            cache_hits: 96_412,
            ..ScanStats::default()
        };
        // 投影字段照 `set_phase` 的规则走：先过状态机，再补"哈希段里停在哪一段"。
        self.set_phase(Phase::Hashing);
        self.stage = Some(solishadow_core::Stage::Full);
        self.stage_done = [620_809, 173_204, 48_211, 0];
        self.stage_total = [620_809, 173_204, 88_410, 0];
        self.stage_bytes = [0, 0, 12_100_000_000, 0];
        self.stage_detail = r"D:\Photos\2023\川西\雪山湖泊.jpg · 续算 8.9 MB".to_string();
        self.rate_bps = 812_000_000.;
        self.rate_history = (0..30).map(|i| 620. + (i as f32 * 17.3) % 210.).collect();
        let file = |dir: &str, name: &str, size: u64, kind| FeedRow {
            row: FileRow::from_path(PathBuf::from(format!("{dir}\\{name}")), size),
            kind,
        };
        self.feed = vec![
            file(
                r"D:\Photos\2023\川西",
                "雪山湖泊.jpg",
                9_812_440,
                solishadow_core::FileKind::Candidate,
            ),
            file(
                r"D:\Photos\2023\川西",
                "雪山湖泊 (1).jpg",
                9_812_440,
                solishadow_core::FileKind::Candidate,
            ),
            file(
                r"D:\Photos\2023\城市",
                "雨夜街道.jpg",
                5_245_012,
                solishadow_core::FileKind::Candidate,
            ),
            file(
                r"D:\Photos\2024\徒步",
                "清晨山谷.jpg",
                8_432_119,
                solishadow_core::FileKind::Candidate,
            ),
            file(
                r"D:\Photos\2025\猫",
                "窗台橘猫.jpg",
                3_126_540,
                solishadow_core::FileKind::Candidate,
            ),
            file(
                r"D:\Photos\2025\咖啡",
                "咖啡拉花.jpg",
                2_870_312,
                solishadow_core::FileKind::Candidate,
            ),
            file(
                r"E:\备份\手机相册\2023",
                "雪山湖泊.jpg",
                9_812_440,
                solishadow_core::FileKind::Candidate,
            ),
            file(
                r"E:\备份\相机卡\2023-09",
                "IMG_9317.jpg",
                9_812_440,
                solishadow_core::FileKind::Candidate,
            ),
            file(
                r"D:\Photos\2022\三亚",
                "冲浪瞬间.jpg",
                6_213_780,
                solishadow_core::FileKind::Candidate,
            ),
            file(
                r"D:\Photos\videos",
                "旅行纪录.mp4",
                1_863_421_952,
                solishadow_core::FileKind::Candidate,
            ),
            file(
                r"D:\Photos\design",
                "海报_终稿.psd",
                428_310_912,
                solishadow_core::FileKind::Candidate,
            ),
            file(
                r"C:\Users\VivianPC\Downloads",
                "项目源码.zip",
                96_774_012,
                solishadow_core::FileKind::Candidate,
            ),
            file(
                r"D:\Photos\docs",
                "产品手册_v3.pdf",
                24_513_211,
                solishadow_core::FileKind::Candidate,
            ),
            file(
                r"D:\Photos\music\专辑A",
                "01 - 夜航.flac",
                48_231_011,
                solishadow_core::FileKind::Candidate,
            ),
            file(
                r"D:\Photos\work",
                "周报_2025-06.docx",
                2_340_112,
                solishadow_core::FileKind::Unique,
            ),
            file(
                r"D:\Photos\scan",
                "扫描件_合同.tif",
                102_311_992,
                solishadow_core::FileKind::Unique,
            ),
            file(
                r"D:\Photos\2025\猫",
                "插画_未命名.png",
                893_211,
                solishadow_core::FileKind::Unique,
            ),
            file(
                r"E:\备份\壁纸",
                "星轨.jpg",
                1_204_881,
                solishadow_core::FileKind::Unique,
            ),
            file(
                r"D:\Photos\2021\旧手机",
                "缩略图_001.jpg",
                32_018,
                solishadow_core::FileKind::SkippedSmall,
            ),
            file(
                r"D:\Photos\2021\旧手机",
                "缩略图_002.jpg",
                41_002,
                solishadow_core::FileKind::SkippedSmall,
            ),
            file(
                r"D:\Photos\2021\旧手机",
                "缩略图_003.jpg",
                28_774,
                solishadow_core::FileKind::SkippedSmall,
            ),
            file(
                r"D:\Photos\2020\截图",
                "timer.png",
                12_004,
                solishadow_core::FileKind::SkippedSmall,
            ),
            file(
                r"D:\Photos\2020\截图",
                "cursor.png",
                8_221,
                solishadow_core::FileKind::SkippedSmall,
            ),
            file(
                r"D:\Photos\2020\截图",
                "loader.gif",
                63_880,
                solishadow_core::FileKind::SkippedSmall,
            ),
            file(
                r"E:\备份\相机卡\2023-09",
                "IMG_9331.jpg",
                0,
                solishadow_core::FileKind::Error,
            ),
        ]
        .into();
        // 演示数据直接灌进窗口，不经 `Msg::File`：累计计数按窗口内容补齐。
        self.feed_counts = FeedTally::default();
        for row in &self.feed {
            self.feed_counts.add(row.kind);
        }
        self.errors.push_back(FileRow::from_path(
            PathBuf::from(r"E:\备份\相机卡\2023-09\IMG_9331.jpg"),
            0,
        ));
        self.scan_elapsed = Some(Duration::from_secs(194));
        self.scan_started = None;
        self.banner = None;
        self.executed = None;
    }

    /// 验收 / 截图专用：把缓存页灌成与原型一致的口径（620,809 已索引、命中 583,912）。
    ///
    /// `SOLISHADOW_DEMO_CACHE=1` 时调用；先借用结果页的 18 组示例数据（"结论：18 组重复"），
    /// 再补上索引状态与一条删除记录 —— 记录写进 `ops.log`（`LOCALAPPDATA` 下），
    /// 与真实删除走同一条 API，验收脚本把 `LOCALAPPDATA` 指到临时目录。
    pub fn seed_cache_demo(&mut self) {
        self.seed_results_demo();
        self.index_stat = IndexStat {
            path: default_index_path(),
            entries: 620_809,
            bytes: 96_468_992,
        };
        // 读盘口径：本轮只读了 2.5 GB，靠索引省掉 18.9 GB；冷扫则是这两者之和。
        self.stats.cache_hits = 583_912;
        self.stats.cache_bytes = 20_293_192_089;
        self.stats.prefix_bytes = 2_684_354_560;
        self.stats.full_bytes = 0;
        self.stats.skipped_small = 12_004;
        self.stats.skipped_nonimage = 8_221;
        self.stats.read_errors = 3;
        let removed: Vec<PathBuf> = (0..12_470)
            .map(|i| PathBuf::from(format!("D:\\Photos\\dup-{i:05}.jpg")))
            .collect();
        crate::ops::append(&removed, 22_979_441_510);
    }

    /// 验收 / 截图专用：把结果页灌成与原型一致的 18 组示例数据。
    ///
    /// `SOLISHADOW_DEMO_RESULTS=1` 时调用；不触发扫描、不碰真实磁盘。图片文件把 `path`
    /// 指向 `design/assets` 样张的临时副本，这样缩略图、分辨率、预览图都是真的能读出来的；
    /// 展示用的 `dir` / `name` 仍是原型里的路径，删除/显示也只碰临时副本。
    pub fn seed_results_demo(&mut self) {
        let file = |dir: &str, name: &str, size: u64| {
            let mut row = match demo_photo(dir, name) {
                Some(path) => {
                    let mut row = FileRow::from_path(path, size);
                    row.mtime = std::fs::metadata(&row.path)
                        .ok()
                        .and_then(|m| m.modified().ok());
                    row
                }
                None => FileRow::from_path(PathBuf::from(format!("{dir}\\{name}")), size),
            };
            // 展示位置照原型：`path` 只用于读图。
            row.name = name.to_string();
            row.dir = dir.to_string();
            row
        };
        let group = |size: u64, files: Vec<FileRow>| GroupRow {
            // 演示数据的哈希按大小派生：流式结果表用 (大小, 哈希) 做键，
            // 全 0 会让所有同大小组互相顶替。
            hash: {
                let mut h = [0u8; 32];
                h[..8].copy_from_slice(&size.to_le_bytes());
                h
            },
            size,
            files,
            provisional: false,
        };

        self.groups = vec![
            group(
                9_812_440,
                vec![
                    file(r"D:\Photos\2023\川西", "雪山湖泊.jpg", 9_812_440),
                    file(r"D:\Photos\2023\川西", "雪山湖泊 (1).jpg", 9_812_440),
                    file(r"E:\备份\手机相册\2023", "雪山湖泊.jpg", 9_812_440),
                    file(r"E:\备份\相机卡\2023-09", "IMG_9317.jpg", 9_812_440),
                    file(
                        r"C:\Users\VivianPC\Downloads",
                        "雪山湖泊 - 副本.jpg",
                        9_812_440,
                    ),
                    file(r"D:\Photos\2023\川西", "雪山湖泊_1.jpg", 9_812_440),
                ],
            ),
            group(
                8_432_119,
                vec![
                    file(r"D:\Photos\2024\徒步", "清晨山谷.jpg", 8_432_119),
                    file(r"D:\Photos\2024\徒步", "清晨山谷 (2).jpg", 8_432_119),
                    file(r"E:\备份\朋友圈素材\2024", "清晨山谷.jpg", 8_432_119),
                    file(r"E:\备份\相机卡\2024-05", "DSC_0442.jpg", 8_432_119),
                ],
            ),
            group(
                3_126_540,
                vec![
                    file(r"D:\Photos\2025\猫", "窗台橘猫.jpg", 3_126_540),
                    file(r"D:\Photos\2025\猫", "窗台橘猫(1).jpg", 3_126_540),
                    file(r"E:\备份\手机相册\2025", "IMG_2201.jpg", 3_126_540),
                    file(
                        r"C:\Users\VivianPC\Downloads",
                        "窗台橘猫 - 副本.jpg",
                        3_126_540,
                    ),
                    file(r"D:\Photos\2025\猫", "窗台橘猫_2.jpg", 3_126_540),
                ],
            ),
            group(
                6_213_780,
                vec![
                    file(r"D:\Photos\2022\三亚", "冲浪瞬间.jpg", 6_213_780),
                    file(r"D:\Photos\2022\三亚", "冲浪瞬间 (1).jpg", 6_213_780),
                    file(r"E:\备份\相机卡\2022-12", "IMG_7781.jpg", 6_213_780),
                ],
            ),
            group(
                5_245_012,
                vec![
                    file(r"D:\Photos\2023\城市", "雨夜街道.jpg", 5_245_012),
                    file(r"D:\Photos\2023\城市", "雨夜街道_1.jpg", 5_245_012),
                    file(r"E:\备份\壁纸", "雨夜街道 (1).jpg", 5_245_012),
                    file(r"E:\备份\相机卡\2023-11", "P1002231.jpg", 5_245_012),
                ],
            ),
            group(
                2_870_312,
                vec![
                    file(r"D:\Photos\2025\咖啡", "咖啡拉花.jpg", 2_870_312),
                    file(r"E:\备份\小红书素材", "咖啡拉花.jpg", 2_870_312),
                    file(
                        r"C:\Users\VivianPC\Downloads",
                        "咖啡拉花 - 副本.jpg",
                        2_870_312,
                    ),
                    file(r"D:\Photos\2025\咖啡", "咖啡拉花 (1).jpg", 2_870_312),
                ],
            ),
            group(
                1_863_421_952,
                vec![
                    file(r"D:\Photos\videos", "旅行纪录.mp4", 1_863_421_952),
                    file(r"E:\备份\视频备份", "旅行纪录.mp4", 1_863_421_952),
                    file(
                        r"C:\Users\VivianPC\Downloads",
                        "旅行纪录 - 副本.mp4",
                        1_863_421_952,
                    ),
                ],
            ),
            group(
                428_310_912,
                vec![
                    file(r"D:\Photos\design", "海报_终稿.psd", 428_310_912),
                    file(r"D:\Photos\design", "海报_终稿 (1).psd", 428_310_912),
                    file(r"E:\备份\设计备份", "海报_终稿_2.psd", 428_310_912),
                ],
            ),
            group(
                96_774_012,
                vec![
                    file(r"C:\Users\VivianPC\Downloads", "项目源码.zip", 96_774_012),
                    file(
                        r"C:\Users\VivianPC\Downloads",
                        "项目源码 (1).zip",
                        96_774_012,
                    ),
                    file(r"E:\备份\归档", "项目源码.zip", 96_774_012),
                    file(r"C:\Users\VivianPC\Downloads", "项目源码_1.zip", 96_774_012),
                ],
            ),
            group(
                24_513_211,
                vec![
                    file(r"D:\Photos\docs", "产品手册_v3.pdf", 24_513_211),
                    file(r"D:\Photos\docs", "产品手册_v3 (1).pdf", 24_513_211),
                    file(r"E:\备份\工作", "产品手册_v3.pdf", 24_513_211),
                ],
            ),
            group(
                48_231_011,
                vec![
                    file(r"D:\Photos\music\专辑A", "01 - 夜航.flac", 48_231_011),
                    file(r"E:\备份\音乐备份\专辑A", "01 - 夜航.flac", 48_231_011),
                    file(
                        r"C:\Users\VivianPC\Downloads",
                        "01 - 夜航 (1).flac",
                        48_231_011,
                    ),
                ],
            ),
            group(
                2_340_112,
                vec![
                    file(r"D:\Photos\work", "周报_2025-06.docx", 2_340_112),
                    file(
                        r"C:\Users\VivianPC\Downloads",
                        "周报_2025-06 (1).docx",
                        2_340_112,
                    ),
                    file(r"E:\备份\工作", "周报_2025-06_1.docx", 2_340_112),
                    file(r"D:\Photos\work", "周报_2025-06 - 副本.docx", 2_340_112),
                ],
            ),
            group(
                734_001_152,
                vec![
                    file(r"D:\Photos\videos", "生日聚会.mov", 734_001_152),
                    file(r"E:\备份\手机相册\2024", "生日聚会.mov", 734_001_152),
                ],
            ),
            group(
                1_840_222,
                vec![
                    file(r"D:\Photos\work", "预算表.xlsx", 1_840_222),
                    file(r"C:\Users\VivianPC\Downloads", "预算表 (1).xlsx", 1_840_222),
                    file(r"E:\备份\工作", "预算表_1.xlsx", 1_840_222),
                ],
            ),
            group(
                3_204_310_016,
                vec![
                    file(
                        r"C:\Users\VivianPC\Downloads",
                        "ubuntu-24.04.iso",
                        3_204_310_016,
                    ),
                    file(r"E:\备份\系统镜像", "ubuntu-24.04 (1).iso", 3_204_310_016),
                ],
            ),
            group(
                2_213_094_401,
                vec![
                    file(r"D:\Photos\archive", "照片归档2023.rar", 2_213_094_401),
                    file(r"E:\备份\归档", "照片归档2023.rar", 2_213_094_401),
                    file(r"E:\备份\归档", "照片归档2023 - 副本.rar", 2_213_094_401),
                ],
            ),
            group(
                893_211,
                vec![
                    file(r"D:\Photos\design", "logo_导出.png", 893_211),
                    file(r"D:\Photos\design", "logo_导出 (1).png", 893_211),
                    file(r"E:\备份\设计备份", "logo_导出_1.png", 893_211),
                ],
            ),
            group(
                102_311_992,
                vec![
                    file(r"D:\Photos\scan", "扫描件_合同.tif", 102_311_992),
                    file(r"E:\备份\归档", "扫描件_合同 (1).tif", 102_311_992),
                ],
            ),
        ];
        self.reindex();
        // 工具栏上的「用时 · 读取」与原型同一组数：4 分 38 秒 / 21.4 GB。
        self.scan_elapsed = Some(Duration::from_secs(278));
        self.stats = ScanStats {
            files_seen: 620_809,
            candidates: 173_204,
            full_bytes: 22_979_441_510,
            ..ScanStats::default()
        };
        self.confirm = Confirm::Full;
        // 对齐原型：原型里 state.stale=false，示例结果就是"当前配置产出的"，
        // 不盖那条「配置已改了」的过期横幅（真扫出来的结果才需要它）。
        self.scan_snapshot = Some(self.snapshot());
        self.results.tab = ResultTab::Images;
        self.results.sort = SortKey::Wasted;
        self.selected = 0;
        self.focus_file = 0;
        self.ever_scanned = true;
        self.scanning = false;
        self.banner = None;
        self.executed = None;
        self.recompute_keep();
    }
}

/// 原型示例里的文件名 → `design/assets` 的样张。
fn demo_asset(name: &str) -> Option<&'static str> {
    let has = |prefix: &str| name.starts_with(prefix);
    if has("雪山湖泊") || has("IMG_9317") {
        Some("lake.jpg")
    } else if has("清晨山谷") || has("DSC_0442") {
        Some("valley.jpg")
    } else if has("窗台橘猫") || has("IMG_2201") {
        Some("cat.jpg")
    } else if has("冲浪瞬间") || has("IMG_7781") {
        Some("surf.jpg")
    } else if has("雨夜街道") || has("P1002231") {
        Some("street.jpg")
    } else if has("咖啡拉花") {
        Some("coffee.jpg")
    } else {
        None
    }
}

/// 把样张复制到临时目录并给每个文件一个独立路径。
///
/// 同一路径会被"判定覆盖 / 缩略图缓存"当成同一个文件，所以同一张样张在组内出现
/// 多次时必须各复制一份（`tag` 由 `dir + name` 派生）。
fn demo_photo(dir: &str, name: &str) -> Option<PathBuf> {
    let asset = demo_asset(name)?;
    let mut src = PathBuf::from("design/assets").join(asset);
    if !src.exists() {
        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        src = manifest.join("../..").join("design/assets").join(asset);
    }
    if !src.exists() {
        return None;
    }
    let out_dir = std::env::temp_dir().join("solishadow-demo-assets");
    std::fs::create_dir_all(&out_dir).ok()?;
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in dir.bytes().chain(name.bytes()) {
        h ^= b as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    let out = out_dir.join(format!("{h:016x}-{asset}"));
    if !out.exists() {
        std::fs::copy(&src, &out).ok()?;
    }
    Some(out)
}
