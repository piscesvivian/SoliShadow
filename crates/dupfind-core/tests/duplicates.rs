//! 内核行为约定：这些测试就是"重复"这个词的定义。

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use dupfind_core::{Confirm, ScanConfig, Silent, scan};

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dupfind-test-{tag}"));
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

/// 64 KiB 以内的文件：前缀即全文，不需要第二阶段。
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
            ..Default::default()
        },
        &Silent,
    );
    assert_eq!(r.groups.len(), 1);
    assert_eq!(r.stats.full_bytes, 0, "短文件不该再读一遍全量");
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
