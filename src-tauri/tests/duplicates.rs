mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use common::*;
use limpawin_lib::cancel::CancelToken;
use limpawin_lib::scanner::duplicates::{
    find_duplicates, hash_file, DuplicatesScan, MIN_BYTES, PARTIAL_BYTES,
};
use limpawin_lib::scanner::ScanError;
use tempfile::TempDir;

const MB: usize = 1024 * 1024;

fn write(path: &Path, content: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

/// `len` bytes of a pattern seeded by `seed`.
fn content(len: usize, seed: u8) -> Vec<u8> {
    (0..len).map(|i| (i % 251) as u8 ^ seed).collect()
}

fn scan(roots: &[PathBuf]) -> DuplicatesScan {
    find_duplicates(roots, &CancelToken::new(), &|_| {}).unwrap()
}

fn names(group: &limpawin_lib::scanner::duplicates::DuplicateGroup) -> Vec<String> {
    group
        .files
        .iter()
        .map(|f| f.path.file_name().unwrap().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn groups_identical_files_and_keeps_the_oldest_first() {
    let tmp = TempDir::new().unwrap();
    let data = content(2 * MB, 1);
    let old = tmp.path().join(r"Documents\report-final.pdf");
    let newer = tmp.path().join(r"Downloads\report (1).pdf");
    let newest = tmp.path().join(r"Desktop\copy.pdf");
    for p in [&old, &newer, &newest] {
        write(p, &data);
    }
    set_mtime(&old, SystemTime::now() - Duration::from_secs(3 * 86_400));
    set_mtime(&newer, SystemTime::now() - Duration::from_secs(86_400));

    let result = scan(&[tmp.path().to_path_buf()]);
    assert_eq!(result.groups.len(), 1);
    let group = &result.groups[0];
    assert_eq!(
        names(group),
        ["report-final.pdf", "report (1).pdf", "copy.pdf"]
    );
    assert_eq!(group.bytes, 2 * MB as u64);
    assert_eq!(group.wasted_bytes(), 4 * MB as u64);
    assert_eq!(group.hash, hash_file(&old, false).unwrap());
}

#[test]
fn same_size_or_same_start_is_not_enough() {
    let tmp = TempDir::new().unwrap();
    // Same size, different from the first byte.
    write(&tmp.path().join("a.bin"), &content(MB, 1));
    write(&tmp.path().join("b.bin"), &content(MB, 2));
    // Same first 64 KB, different after.
    let mut c = content(MB, 3);
    write(&tmp.path().join("c.bin"), &c);
    c[PARTIAL_BYTES + 10] ^= 0xff;
    write(&tmp.path().join("d.bin"), &c);

    assert!(scan(&[tmp.path().to_path_buf()]).groups.is_empty());
}

#[test]
fn ignores_small_files_and_skipped_folders() {
    let tmp = TempDir::new().unwrap();
    let small = content(MIN_BYTES as usize - 1, 4);
    write(&tmp.path().join("a.txt"), &small);
    write(&tmp.path().join("b.txt"), &small);
    let big = content(MB, 5);
    write(&tmp.path().join("keep.bin"), &big);
    write(&tmp.path().join(r"app\node_modules\x.bin"), &big);
    write(&tmp.path().join(r"repo\.git\objects\y.bin"), &big);
    write(&tmp.path().join(r"AppData\Local\z.bin"), &big);

    let result = scan(&[tmp.path().to_path_buf()]);
    assert!(result.groups.is_empty());
    assert_eq!(result.scanned_files, 1);
}

#[test]
fn nested_and_missing_roots_are_scanned_once() {
    let tmp = TempDir::new().unwrap();
    let data = content(MB, 6);
    write(&tmp.path().join(r"Documents\a.bin"), &data);
    write(&tmp.path().join(r"Documents\sub\b.bin"), &data);

    let result = scan(&[
        tmp.path().join("Documents"),
        tmp.path().join(r"Documents\sub"),
        tmp.path().join("missing"),
    ]);
    assert_eq!(result.scanned_files, 2);
    assert_eq!(result.groups[0].files.len(), 2);
}

#[cfg(windows)]
#[test]
fn does_not_follow_junctions() {
    let tmp = TempDir::new().unwrap();
    let data = content(MB, 7);
    write(&tmp.path().join(r"real\a.bin"), &data);
    make_junction(&tmp.path().join("link"), &tmp.path().join("real"));

    let result = scan(&[tmp.path().to_path_buf()]);
    assert!(result.groups.is_empty());
    assert_eq!(result.scanned_files, 1);
}

#[test]
fn largest_waste_comes_first() {
    let tmp = TempDir::new().unwrap();
    let small = content(MB, 8);
    let big = content(3 * MB, 9);
    for name in ["s1", "s2", "s3"] {
        write(&tmp.path().join(name), &small);
    }
    for name in ["b1", "b2"] {
        write(&tmp.path().join(name), &big);
    }
    let result = scan(&[tmp.path().to_path_buf()]);
    let wasted: Vec<_> = result.groups.iter().map(|g| g.wasted_bytes()).collect();
    assert_eq!(wasted, [3 * MB as u64, 2 * MB as u64]);
}

#[test]
fn cancelled_scan_returns_cancelled() {
    let tmp = TempDir::new().unwrap();
    write(&tmp.path().join("a.bin"), &content(MB, 1));
    let cancel = CancelToken::new();
    cancel.cancel();
    let result = find_duplicates(&[tmp.path().to_path_buf()], &cancel, &|_| {});
    assert!(matches!(result, Err(ScanError::Cancelled)));
}

#[test]
fn scanning_deletes_nothing() {
    let tmp = TempDir::new().unwrap();
    let data = content(MB, 1);
    write(&tmp.path().join("a.bin"), &data);
    write(&tmp.path().join("b.bin"), &data);
    let before = snapshot_tree(tmp.path());
    scan(&[tmp.path().to_path_buf()]);
    assert_eq!(snapshot_tree(tmp.path()), before);
}
