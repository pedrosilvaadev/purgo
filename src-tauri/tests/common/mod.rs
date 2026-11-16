//! Helpers shared by integration tests. Everything happens inside a `TempDir`.
#![allow(dead_code)]

use std::fs;
use std::path::Path;
use std::process::Command;

pub fn write_file(path: &Path, len: usize) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, vec![b'x'; len]).unwrap();
}

/// Creates a directory junction with `mklink /J` (no admin rights needed).
pub fn make_junction(link: &Path, target: &Path) {
    let status = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .output()
        .unwrap();
    assert!(status.status.success(), "mklink /J failed: {status:?}");
}

/// Creates a directory symlink. Returns false when the OS refuses (symlinks need Developer
/// Mode or admin rights on Windows), so tests can skip instead of failing.
pub fn try_make_dir_symlink(link: &Path, target: &Path) -> bool {
    #[cfg(windows)]
    let result = std::os::windows::fs::symlink_dir(target, link);
    #[cfg(not(windows))]
    let result = std::os::unix::fs::symlink(target, link);
    match result {
        Ok(()) => true,
        Err(err) => {
            eprintln!("skipping symlink case: {err}");
            false
        }
    }
}

/// Denies directory listing to Everyone. The owner keeps WRITE_DAC, so `restore_listing`
/// can undo it and `TempDir` can clean up.
pub fn deny_listing(dir: &Path) {
    let out = Command::new("icacls")
        .arg(dir)
        .args(["/deny", "*S-1-1-0:(RD)"])
        .output()
        .unwrap();
    assert!(out.status.success(), "icacls /deny failed: {out:?}");
}

pub fn restore_listing(dir: &Path) {
    let _ = Command::new("icacls")
        .arg(dir)
        .args(["/remove:d", "*S-1-1-0"])
        .output();
}
