mod common;

use std::fs;
use std::time::Duration;

use common::*;
use purgo_lib::cancel::CancelToken;
use purgo_lib::scanner::size::{dir_size, SizeOptions};
use purgo_lib::scanner::ScanError;
use tempfile::TempDir;

fn size(path: &std::path::Path) -> purgo_lib::scanner::size::SizeResult {
    dir_size(path, &SizeOptions::default(), &CancelToken::new()).unwrap()
}

#[test]
fn measures_a_known_tree() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    write_file(&root.join("a.bin"), 100);
    write_file(&root.join("sub/b.bin"), 250);
    write_file(&root.join("sub/deeper/c.bin"), 1_000);
    write_file(&root.join("sub/deeper/empty.bin"), 0);
    fs::create_dir_all(root.join("empty-dir")).unwrap();

    let result = size(root);
    assert_eq!(result.bytes, 1_350);
    assert_eq!(result.files, 4);
    assert_eq!(result.errors, 0);
    assert_eq!(result.reparse_points, 0);
}

#[test]
fn measures_a_single_file() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("one.bin");
    write_file(&file, 42);
    let result = size(&file);
    assert_eq!((result.bytes, result.files), (42, 1));
}

#[test]
fn empty_directory_is_zero() {
    let tmp = TempDir::new().unwrap();
    assert_eq!(size(tmp.path()).bytes, 0);
}

#[test]
fn missing_path_is_an_error() {
    let tmp = TempDir::new().unwrap();
    let err = dir_size(
        &tmp.path().join("nope"),
        &SizeOptions::default(),
        &CancelToken::new(),
    )
    .unwrap_err();
    assert!(matches!(err, ScanError::Io { .. }));
}

#[test]
fn does_not_follow_junctions() {
    let tmp = TempDir::new().unwrap();
    let outside = tmp.path().join("outside");
    write_file(&outside.join("big.bin"), 10_000);
    let scanned = tmp.path().join("scanned");
    write_file(&scanned.join("small.bin"), 10);
    make_junction(&scanned.join("link"), &outside);

    let result = size(&scanned);
    assert_eq!(result.bytes, 10);
    assert_eq!(result.files, 1);
    assert_eq!(result.reparse_points, 1);
}

#[test]
fn refuses_a_junction_as_the_root() {
    let tmp = TempDir::new().unwrap();
    let target = tmp.path().join("target");
    write_file(&target.join("f.bin"), 10);
    let link = tmp.path().join("link");
    make_junction(&link, &target);

    let err = dir_size(&link, &SizeOptions::default(), &CancelToken::new()).unwrap_err();
    assert!(matches!(err, ScanError::ReparsePoint(_)));
}

#[test]
fn does_not_follow_symlinks() {
    let tmp = TempDir::new().unwrap();
    let outside = tmp.path().join("outside");
    write_file(&outside.join("big.bin"), 10_000);
    let scanned = tmp.path().join("scanned");
    write_file(&scanned.join("small.bin"), 10);
    if !try_make_dir_symlink(&scanned.join("link"), &outside) {
        return;
    }

    let result = size(&scanned);
    assert_eq!(result.bytes, 10);
    assert_eq!(result.reparse_points, 1);
}

#[test]
fn counts_unreadable_folders_as_errors() {
    let tmp = TempDir::new().unwrap();
    write_file(&tmp.path().join("ok.bin"), 5);
    let locked = tmp.path().join("locked");
    write_file(&locked.join("hidden.bin"), 1_000);
    deny_listing(&locked);

    let result = dir_size(tmp.path(), &SizeOptions::default(), &CancelToken::new());
    restore_listing(&locked);

    let result = result.unwrap();
    assert_eq!(result.bytes, 5);
    assert_eq!(result.errors, 1);
}

#[test]
fn skips_files_newer_than_min_age() {
    let tmp = TempDir::new().unwrap();
    write_file(&tmp.path().join("fresh.bin"), 500);
    let opts = SizeOptions {
        min_age: Some(Duration::from_secs(24 * 3600)),
        ..SizeOptions::default()
    };
    let result = dir_size(tmp.path(), &opts, &CancelToken::new()).unwrap();
    assert_eq!(result.bytes, 0);
    assert_eq!(result.skipped_recent, 1);
}

#[test]
fn cancelled_scan_returns_cancelled() {
    let tmp = TempDir::new().unwrap();
    write_file(&tmp.path().join("sub/f.bin"), 5);
    let cancel = CancelToken::new();
    cancel.cancel();
    let err = dir_size(tmp.path(), &SizeOptions::default(), &cancel).unwrap_err();
    assert!(matches!(err, ScanError::Cancelled));
}

#[test]
fn cancelling_a_running_scan_returns_within_a_second() {
    let tmp = TempDir::new().unwrap();
    for d in 0..60 {
        for f in 0..50 {
            write_file(&tmp.path().join(format!("{d}/{f}.bin")), 1);
        }
    }
    let cancel = CancelToken::new();
    let canceller = cancel.clone();
    let cancelled_at = std::sync::Arc::new(std::sync::Mutex::new(None));
    let slot = cancelled_at.clone();
    let handle = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(2));
        *slot.lock().unwrap() = Some(std::time::Instant::now());
        canceller.cancel();
    });

    // The walk may finish before the cancellation lands; either outcome is fine. What matters is
    // that it never keeps running for a second after `cancel()`.
    let outcome = dir_size(tmp.path(), &SizeOptions::default(), &cancel);
    let returned_at = std::time::Instant::now();
    handle.join().unwrap();
    if let Some(at) = *cancelled_at.lock().unwrap() {
        assert!(returned_at.saturating_duration_since(at) < Duration::from_secs(1));
    }
    assert!(matches!(outcome, Ok(_) | Err(ScanError::Cancelled)));
}

#[test]
fn honours_exclude_patterns_at_any_depth() {
    let tmp = TempDir::new().unwrap();
    write_file(&tmp.path().join("keep.bin"), 10);
    write_file(&tmp.path().join("skip.lock"), 1_000);
    write_file(&tmp.path().join("sub/Important/data.bin"), 1_000);
    write_file(&tmp.path().join("sub/other.bin"), 5);
    let opts = SizeOptions {
        exclude: vec!["*.lock".into(), "important".into()],
        ..SizeOptions::default()
    };
    let result = dir_size(tmp.path(), &opts, &CancelToken::new()).unwrap();
    assert_eq!(result.bytes, 15);
    assert_eq!(result.files, 2);
}
