//! Helpers shared by integration tests. Everything happens inside a `TempDir`.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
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

/// Every file under `root` with its size, sorted. Used to prove that nothing was deleted.
pub fn snapshot_tree(root: &Path) -> Vec<(PathBuf, u64)> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let entry = entry.unwrap();
            let meta = fs::symlink_metadata(entry.path()).unwrap();
            if meta.is_dir() && !meta.file_type().is_symlink() {
                stack.push(entry.path());
            }
            out.push((entry.path(), if meta.is_dir() { 0 } else { meta.len() }));
        }
    }
    out.sort();
    out
}

/// Sets the last write time of a file or folder.
pub fn set_mtime(path: &Path, time: std::time::SystemTime) {
    let mut options = fs::File::options();
    options.write(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_BACKUP_SEMANTICS: needed to open a directory.
        options.custom_flags(0x0200_0000);
    }
    options.open(path).unwrap().set_modified(time).unwrap();
}
