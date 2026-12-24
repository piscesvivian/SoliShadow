//! 内核行为约定：这些测试就是"重复"这个词的定义。

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use solishadow_core::{Confirm, EnumMethod, ScanConfig, Silent, scan};

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("solishadow-test-{tag}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let p = dir.join(name);
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    let mut f = fs::File::create(&p).unwrap();
    f.write_all(bytes).unwrap();
    p
}

fn big(len: usize, fill: u8) -> Vec<u8> {
    vec![fill; len]
}

/// 两份相同的 128 KiB 文件必须被认出来；第三份不同内容不能被卷进来。
#[test]
fn finds_exact_duplicates() {
    let dir = scratch("exact");
    let a = big(128 * 1024, 0xAB);
    write(&dir, "IMG_0001.jpg", &a);
    write(&dir, "IMG_0001 (1).jpg", &a);
    write(&dir, "other.jpg", &big(128 * 1024, 0xCD));

    let cfg = ScanConfig {
        min_size: 64 * 1024,
        ..Default::default()
    };
    let r = scan(&[dir], &cfg, &Silent);

    assert_eq!(r.groups.len(), 1, "只应有一组重复");
    assert_eq!(r.groups[0].files.len(), 2);
    // 建议保留的应是干净名字
    let keep = r.groups[0].files[0]
        .path
        .file_name()
        .unwrap()
        .to_string_lossy()
        .to_string();
    assert_eq!(keep, "IMG_0001.jpg");
    assert_eq!(r.stats.wasted_bytes, 128 * 1024);
}

/// 小于阈值的文件直接不参与，哪怕内容一样。
#[test]
fn respects_min_size() {
    let dir = scratch("minsize");
    write(&dir, "a.txt", b"small");
    write(&dir, "b.txt", b"small");

    let cfg = ScanConfig {
        min_size: 64 * 1024,
        ..Default::default()
    };
    let r = scan(&[dir], &cfg, &Silent);
    assert!(r.groups.is_empty());
    assert_eq!(r.stats.skipped_small, 2);
}

/// 关键差异：只比前缀 64 KiB 时，前缀相同、后半段不同的两个文件会被误判为重复；
/// 全量确认必须把它们分开。这就是"采样确认"只能作为快速模式的原因。
#[test]
fn prefix_collision_only_survives_in_sample_mode() {
    let dir = scratch("prefix");
    let mut a = big(200 * 1024, 0x11);
    let mut b = a.clone();
    a[150 * 1024] = 0x01; // 差异落在前缀之后
    b[150 * 1024] = 0x02;
    write(&dir, "a.jpg", &a);
    write(&dir, "b.jpg", &b);

    let sample = scan(
        std::slice::from_ref(&dir),
        &ScanConfig {
            confirm: Confirm::Sample,
            ..Default::default()
        },
        &Silent,
    );
    assert_eq!(sample.groups.len(), 1, "采样模式看不到后半段的差异");
    assert_eq!(sample.groups[0].confidence, Confirm::Sample);

    let full = scan(
        std::slice::from_ref(&dir),
        &ScanConfig {
            confirm: Confirm::Full,
            ..Default::default()
        },
        &Silent,
    );
    assert!(full.groups.is_empty(), "全量确认必须区分这两个文件");

    let byte = scan(
        &[dir],
        &ScanConfig {
            confirm: Confirm::Byte,
            ..Default::default()
        },
        &Silent,
    );
    assert!(byte.groups.is_empty());
}

/// 窗口覆盖全文件的短文件：前缀即全文，不需要第二阶段。
#[test]
fn short_files_are_exact_without_full_pass() {
    let dir = scratch("short");
    let a = big(64 * 1024 - 1, 0x5A);
    write(&dir, "a.bin", &a);
    write(&dir, "b.bin", &a);

    let r = scan(
        &[dir],
        &ScanConfig {
            min_size: 1024,
            // 显式用 64 KiB 窗口，让"短文件"的判定与窗口口径一致。
            prefix_len: 64 * 1024,
            ..Default::default()
        },
        &Silent,
    );
    assert_eq!(r.groups.len(), 1);
    assert_eq!(r.stats.full_bytes, 0, "短文件不该再读一遍全量");
}

/// 窗口是可选项：默认 8 KiB，选了 64 KiB 就按 64 KiB 读，统计里要如实记账。
#[test]
fn prefix_window_is_configurable_and_reported() {
    let dir = scratch("window");
    let a = big(200 * 1024, 0x6B);
    write(&dir, "a.jpg", &a);
    write(&dir, "b.jpg", &a);

    let small = scan(
        std::slice::from_ref(&dir),
        &ScanConfig {
            min_size: 1024,
            confirm: Confirm::Sample,
            ..Default::default()
        },
        &Silent,
    );
    assert_eq!(small.stats.prefix_len, 8 * 1024);
    assert_eq!(small.stats.prefix_bytes, 2 * 8 * 1024);

    let wide = scan(
        &[dir],
        &ScanConfig {
            min_size: 1024,
            confirm: Confirm::Sample,
            prefix_len: 64 * 1024,
            ..Default::default()
        },
        &Silent,
    );
    assert_eq!(wide.stats.prefix_len, 64 * 1024);
    assert_eq!(wide.stats.prefix_bytes, 2 * 64 * 1024);
}

/// 「只比对图片」在枚举阶段就过滤掉非图片，并单独记账（结果页的空态诊断要用）。
#[test]
fn images_only_skips_non_images() {
    let dir = scratch("images-only");
    let a = big(128 * 1024, 0x42);
    write(&dir, "a.jpg", &a);
    write(&dir, "a (1).jpg", &a);
    write(&dir, "notes.txt", &a);
    write(&dir, "notes (1).txt", &a);

    let r = scan(
        &[dir],
        &ScanConfig {
            images_only: true,
            ..Default::default()
        },
        &Silent,
    );
    assert_eq!(r.groups.len(), 1, "只有 jpg 参与比对");
    assert_eq!(r.stats.skipped_nonimage, 2);
}

/// 第二次带索引扫描：全量阶段命中缓存，不读盘，并把省下的字节记进统计。
#[test]
fn index_hits_report_saved_bytes() {
    let dir = scratch("index-saved");
    let a = big(128 * 1024, 0x31);
    write(&dir, "a.bin", &a);
    write(&dir, "b.bin", &a);

    let cache_path = dir.join("index.bin");
    let cfg = ScanConfig {
        min_size: 1024,
        cache: Some(solishadow_core::index::shared(&cache_path)),
        ..Default::default()
    };
    let first = scan(std::slice::from_ref(&dir), &cfg, &Silent);
    assert_eq!(first.groups.len(), 1);
    if let Some(c) = &cfg.cache {
        c.lock().unwrap().save().unwrap();
    }

    let second = scan(&[dir], &cfg, &Silent);
    assert_eq!(second.groups.len(), 1);
    assert_eq!(second.stats.cache_hits, 2);
    assert_eq!(second.stats.cache_bytes, 2 * 128 * 1024);
    assert_eq!(second.stats.full_bytes, 0, "命中缓存就不该再读全量");
    // 前缀阶段也查索引：第二轮连窗口都不该读。这是"同一目录连扫两次"的核心承诺。
    assert_eq!(second.stats.prefix_bytes, 0, "命中缓存就不该再读前缀");
}

/// 采样档的命中只省下窗口那一段：第二轮读盘为 0，省下的量 = 窗口 × 命中数。
///
/// 按整份文件大小累加会把真实相册上的 143.8 MB 记成 46.2 GB（8 KB × 18,411 个
/// 128 KiB 文件），高估约 320 倍。这条守的就是这个口径。
#[test]
fn index_sample_hits_save_only_the_window() {
    let dir = scratch("index-saved-sample");
    let a = big(128 * 1024, 0x52);
    write(&dir, "a.bin", &a);
    write(&dir, "b.bin", &a);

    let cache_path = dir.join("index.bin");
    let cfg = ScanConfig {
        min_size: 1024,
        confirm: Confirm::Sample,
        prefix_len: 8 * 1024,
        cache: Some(solishadow_core::index::shared(&cache_path)),
        ..Default::default()
    };
    let first = scan(std::slice::from_ref(&dir), &cfg, &Silent);
    assert_eq!(first.groups.len(), 1);
    if let Some(c) = &cfg.cache {
        c.lock().unwrap().save().unwrap();
    }

    let second = scan(&[dir], &cfg, &Silent);
    assert_eq!(second.stats.prefix_bytes, 0, "命中就不该再读前缀");
    assert_eq!(second.stats.full_bytes, 0, "采样档没有全量阶段");
    assert_eq!(second.stats.cache_hits, 2);
    assert_eq!(
        second.stats.cache_bytes,
        2 * 8 * 1024,
        "采样档省下的只是窗口，不能按整份文件大小记账"
    );
}

/// 同一个文件夹换一种写法再扫（整条路径小写 / 正斜杠 / `\\?\` 长路径前缀）：
/// 必须仍然命中，而且索引里不能给同一份文件堆出第二行。
///
/// 这条守的是一个真实缺陷：索引键曾经是"枚举出来的原样路径"，而 `Path::eq` 是逐字节
/// 比较，于是"重复扫描相同文件夹"在盘符大小写不同时全部重算、命中 0，库里条目还翻倍。
#[test]
fn index_hits_survive_path_spelling_changes() {
    let dir = scratch("index-spelling");
    let a = big(128 * 1024, 0x7A);
    write(&dir, "a.jpg", &a);
    write(&dir, "b.jpg", &a);

    let cache_path = dir.join("index.db");
    let cold = solishadow_core::index::shared(&cache_path);
    let first = scan(
        std::slice::from_ref(&dir),
        &ScanConfig {
            min_size: 1024,
            cache: Some(cold.clone()),
            ..Default::default()
        },
        &Silent,
    );
    assert_eq!(first.groups.len(), 1);
    assert_eq!(first.stats.cache_hits, 0, "第一次是冷扫");
    // 收尾落盘：与 `ScanJob` 扫描线程结束时做的事一致
    cold.lock().unwrap().save().unwrap();

    let spellings = [
        dir.to_string_lossy().to_lowercase(),
        dir.to_string_lossy().replace('\\', "/"),
        format!(r"\\?\{}", dir.display()),
    ];
    for s in spellings {
        // 每次都重开一份索引：等价于"关掉程序再扫一次"。
        let again = scan(
            &[PathBuf::from(&s)],
            &ScanConfig {
                min_size: 1024,
                cache: Some(solishadow_core::index::shared(&cache_path)),
                ..Default::default()
            },
            &Silent,
        );
        assert_eq!(again.groups.len(), 1, "写法 {s} 的结论不变");
        assert_eq!(again.stats.cache_hits, 2, "写法 {s} 应当两个文件全命中");
        assert_eq!(again.stats.prefix_bytes, 0, "写法 {s} 不该再读前缀");
    }

    let mut idx = solishadow_core::Index::open(&cache_path);
    assert_eq!(idx.len(), 2, "换写法不能给同一份文件堆出第二行");
}

/// NTFS 直读：拿得到卷句柄时枚举结果必须与目录遍历一致；
/// 拿不到（非管理员 / 非 NTFS）时返回 None，由 scan 自动回退，结果不受影响。
#[test]
fn mft_enumeration_matches_walk_or_falls_back() {
    let dir = scratch("mft");
    let a = big(128 * 1024, 0x5A);
    write(&dir, "a.jpg", &a);
    write(&dir, "b.jpg", &a);
    write(&dir, "c.jpg", &big(128 * 1024, 0x11));

    let direct = solishadow_core::volume::enumerate_mft(&dir, 1024, false, false, &Silent);
    match &direct {
        None => eprintln!("MFT 直读不可用（通常是缺少管理员权限），已回退目录遍历"),
        Some(e) => {
            assert_eq!(e.method, EnumMethod::Mft);
            assert_eq!(e.files_seen, 3, "三个文件都应被 MFT 枚举到");
            assert_eq!(
                e.buckets.get(&(128 * 1024)).map(|v| v.len()),
                Some(3),
                "同尺寸文件要落进同一个桶"
            );
        }
    }

    // 不论走哪条路，scan 都要给出同一份结论。
    let r = scan(&[dir], &ScanConfig { min_size: 1024, ..Default::default() }, &Silent);
    assert_eq!(r.groups.len(), 1);
    assert_eq!(r.groups[0].files.len(), 2);
    if direct.is_some() {
        assert_eq!(r.stats.enum_method, EnumMethod::Mft);
    }
}

/// 两个扫描位置（同一块盘）：分设备队列不能把跨位置的重复拆散，
/// 设备统计要按位置分开记账（设计文档 §8.5）。
#[test]
fn partitions_two_roots_and_reports_devices() {
    let a = scratch("roots-a");
    let b = scratch("roots-b");
    let bytes = big(128 * 1024, 0x99);
    write(&a, "x.jpg", &bytes);
    write(&b, "y.jpg", &bytes);

    let r = scan(
        &[a, b],
        &ScanConfig {
            min_size: 1024,
            ..Default::default()
        },
        &Silent,
    );
    assert_eq!(r.groups.len(), 1, "跨位置的同内容文件必须归到一组");
    assert_eq!(r.groups[0].files.len(), 2);
    assert_eq!(r.devices.len(), 2, "每个位置一条设备统计");
    for d in &r.devices {
        assert_eq!(d.files, 1, "每个位置一个文件");
        assert!(d.read > 0, "读取字节应按位置记账");
        assert!(d.concurrency >= 1);
    }
    let total_read: u64 = r.devices.iter().map(|d| d.read).sum();
    assert_eq!(total_read, r.stats.prefix_bytes + r.stats.full_bytes);
}

/// 三个副本、跨两个目录：必须归到一组，且组内第一项来自更浅的目录。
#[test]
fn merges_across_directories_and_prefers_shallow() {
    let dir = scratch("cross");
    let a = big(100 * 1024, 0x77);
    write(&dir, "keep.jpg", &a);
    write(&dir, "backup/deep/keep_2.jpg", &a);
    write(&dir, "backup/keep (1).jpg", &a);

    let r = scan(&[dir], &ScanConfig::default(), &Silent);
    assert_eq!(r.groups.len(), 1);
    assert_eq!(r.groups[0].files.len(), 3);
    let first = r.groups[0].files[0]
        .path
        .to_string_lossy()
        .replace('\\', "/");
    assert!(
        first.ends_with("/keep.jpg"),
        "第一项应是浅层的干净名字，实际 {first}"
    );
    assert_eq!(r.stats.wasted_bytes, 2 * 100 * 1024);
}
