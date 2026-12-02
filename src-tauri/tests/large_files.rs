mod common;

use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};

use common::*;
use limpawin_lib::cancel::CancelToken;
use limpawin_lib::scanner::large_files::{
    find_large_files, is_skipped_dir, LargeFilesProgress, MIN_MIN_BYTES,
};
use limpawin_lib::scanner::ScanError;
use tempfile::TempDir;

const MB: usize = 1024 * 1024;

fn scan(root: &std::path::Path, min: u64) -> limpawin_lib::scanner::large_files::LargeFilesScan {
    find_large_files(root, min, &CancelToken::new(), &|_| {}).unwrap()
}

fn names(scan: &limpawin_lib::scanner::large_files::LargeFilesScan) -> Vec<String> {
    scan.files
        .iter()
        .map(|f| f.path.file_name().unwrap().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn finds_files_at_or_above_the_minimum_largest_first() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    write_file(&root.join("Videos/movie.mkv"), 3 * MB);
    write_file(&root.join("Downloads/setup.iso"), 2 * MB);
    write_file(&root.join("Documents/deep/a/b/exact.bin"), 2 * MB);
    write_file(&root.join("Documents/small.txt"), MB - 1);

    let result = scan(root, 2 * MB as u64);
    assert_eq!(names(&result), ["movie.mkv", "exact.bin", "setup.iso"]);
    assert_eq!(result.matched, 3);
    assert_eq!(result.scanned_files, 4);
    assert_eq!(result.files[0].bytes, 3 * MB as u64);
    assert!(result.files[0].modified_ms.is_some());
}

#[test]
fn skips_appdata_node_modules_and_git() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    write_file(&root.join("AppData/Local/big.bin"), 2 * MB);
    write_file(&root.join("code/app/node_modules/pkg/big.node"), 2 * MB);
    write_file(&root.join("code/app/.git/objects/pack/big.pack"), 2 * MB);
    write_file(&root.join("code/app/release.zip"), 2 * MB);

    let result = scan(root, MIN_MIN_BYTES);
    assert_eq!(names(&result), ["release.zip"]);
    assert!(is_skipped_dir("APPDATA") && is_skipped_dir("Node_Modules") && is_skipped_dir(".GIT"));
    assert!(!is_skipped_dir("Documents"));
}

#[cfg(windows)]
#[test]
fn does_not_follow_junctions() {
    let tmp = TempDir::new().unwrap();
    let outside = TempDir::new().unwrap();
    write_file(&outside.path().join("elsewhere.bin"), 2 * MB);
    make_junction(&tmp.path().join("link"), outside.path());

    let result = scan(tmp.path(), MIN_MIN_BYTES);
    assert!(result.files.is_empty());
    assert_eq!(result.scanned_files, 0);
}

#[test]
fn minimum_is_raised_to_one_megabyte() {
    let tmp = TempDir::new().unwrap();
    write_file(&tmp.path().join("tiny.bin"), 10);
    write_file(&tmp.path().join("one.bin"), MB);
    assert_eq!(names(&scan(tmp.path(), 0)), ["one.bin"]);
}

#[test]
fn cancelled_scan_returns_cancelled() {
    let tmp = TempDir::new().unwrap();
    write_file(&tmp.path().join("a.bin"), 10);
    let cancel = CancelToken::new();
    cancel.cancel();
    let result = find_large_files(tmp.path(), MIN_MIN_BYTES, &cancel, &|_| {});
    assert!(matches!(result, Err(ScanError::Cancelled)));
}

#[test]
fn reports_progress_on_large_trees() {
    let tmp = TempDir::new().unwrap();
    for i in 0..5_000 {
        fs::write(tmp.path().join(format!("f{i}.txt")), b"x").unwrap();
    }
    let calls = AtomicU64::new(0);
    let on_progress = |p: LargeFilesProgress| {
        assert_eq!(p.scanned_files % 5_000, 0);
        calls.fetch_add(1, Ordering::Relaxed);
    };
    find_large_files(tmp.path(), MIN_MIN_BYTES, &CancelToken::new(), &on_progress).unwrap();
    assert_eq!(calls.load(Ordering::Relaxed), 1);
}

#[test]
fn scanning_deletes_nothing() {
    let tmp = TempDir::new().unwrap();
    write_file(&tmp.path().join("Videos/movie.mkv"), 2 * MB);
    let before = snapshot_tree(tmp.path());
    scan(tmp.path(), MIN_MIN_BYTES);
    assert_eq!(snapshot_tree(tmp.path()), before);
}
