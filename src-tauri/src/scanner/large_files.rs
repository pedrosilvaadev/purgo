//! Large files finder (channel 5, PLAN.md step 5.1). Read-only.
//!
//! Walks the user profile in parallel, skipping `AppData`, `node_modules`, `.git` and every
//! reparse point (junctions, symbolic links, OneDrive placeholders), and keeps the files at or
//! above a minimum size.

use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use rayon::prelude::*;
use serde::Serialize;
use specta::Type;

use super::size::is_reparse_point;
use super::ScanError;
use crate::cancel::CancelToken;

/// Default minimum size: 300 MB.
pub const DEFAULT_MIN_BYTES: u64 = 300 * 1024 * 1024;
/// Smallest accepted minimum (1 MB), so the list stays useful and small.
pub const MIN_MIN_BYTES: u64 = 1024 * 1024;
/// At most this many files are returned (the largest ones).
pub const MAX_RESULTS: usize = 2_000;
/// Folder names never entered, at any depth (case-insensitive).
pub const SKIPPED_DIRS: [&str; 3] = ["AppData", "node_modules", ".git"];
/// A progress callback runs after every this many files.
const PROGRESS_EVERY: u64 = 5_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LargeFile {
    pub path: PathBuf,
    #[specta(type = specta_typescript::Number)]
    pub bytes: u64,
    /// Last write, in milliseconds since the Unix epoch.
    #[specta(type = Option<specta_typescript::Number>)]
    pub modified_ms: Option<u64>,
    /// Last access, in milliseconds since the Unix epoch. Windows may update it lazily.
    #[specta(type = Option<specta_typescript::Number>)]
    pub accessed_ms: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LargeFilesScan {
    /// Largest first, at most [`MAX_RESULTS`].
    pub files: Vec<LargeFile>,
    /// Files at or above the minimum, including those beyond [`MAX_RESULTS`].
    #[specta(type = specta_typescript::Number)]
    pub matched: u64,
    #[specta(type = specta_typescript::Number)]
    pub scanned_files: u64,
    /// Entries that could not be read.
    #[specta(type = specta_typescript::Number)]
    pub errors: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LargeFilesProgress {
    #[specta(type = specta_typescript::Number)]
    pub scanned_files: u64,
    #[specta(type = specta_typescript::Number)]
    pub matched: u64,
}

struct Walk<'a> {
    min_bytes: u64,
    cancel: &'a CancelToken,
    on_progress: &'a (dyn Fn(LargeFilesProgress) + Sync),
    scanned: AtomicU64,
    errors: AtomicU64,
    found: Mutex<Vec<LargeFile>>,
}

/// Finds files of at least `min_bytes` (raised to [`MIN_MIN_BYTES`]) below `root`.
pub fn find_large_files(
    root: &Path,
    min_bytes: u64,
    cancel: &CancelToken,
    on_progress: &(dyn Fn(LargeFilesProgress) + Sync),
) -> Result<LargeFilesScan, ScanError> {
    let meta = fs::symlink_metadata(root).map_err(|source| ScanError::Io {
        path: root.to_path_buf(),
        source,
    })?;
    if is_reparse_point(&meta) {
        return Err(ScanError::ReparsePoint(root.to_path_buf()));
    }

    let walk = Walk {
        min_bytes: min_bytes.max(MIN_MIN_BYTES),
        cancel,
        on_progress,
        scanned: AtomicU64::new(0),
        errors: AtomicU64::new(0),
        found: Mutex::new(Vec::new()),
    };
    walk.dir(root);
    if cancel.is_cancelled() {
        return Err(ScanError::Cancelled);
    }

    let mut files = walk
        .found
        .into_inner()
        .map_err(|e| ScanError::Environment(e.to_string()))?;
    let matched = files.len() as u64;
    files.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
    files.truncate(MAX_RESULTS);
    Ok(LargeFilesScan {
        files,
        matched,
        scanned_files: walk.scanned.into_inner(),
        errors: walk.errors.into_inner(),
    })
}

/// Whether the walker skips a folder with this name.
pub fn is_skipped_dir(name: &str) -> bool {
    SKIPPED_DIRS.iter().any(|s| s.eq_ignore_ascii_case(name))
}

impl Walk<'_> {
    fn dir(&self, dir: &Path) {
        if self.cancel.is_cancelled() {
            return;
        }
        let Ok(entries) = fs::read_dir(dir) else {
            self.errors.fetch_add(1, Ordering::Relaxed);
            return;
        };
        let mut subdirs = Vec::new();
        for entry in entries {
            let Ok(entry) = entry else {
                self.errors.fetch_add(1, Ordering::Relaxed);
                continue;
            };
            let Ok(meta) = entry.metadata() else {
                self.errors.fetch_add(1, Ordering::Relaxed);
                continue;
            };
            if is_reparse_point(&meta) {
                continue;
            }
            if meta.is_dir() {
                if !is_skipped_dir(&entry.file_name().to_string_lossy()) {
                    subdirs.push(entry.path());
                }
            } else {
                self.file(entry.path(), &meta);
            }
        }
        subdirs.par_iter().for_each(|sub| self.dir(sub));
    }

    fn file(&self, path: PathBuf, meta: &Metadata) {
        let scanned = self.scanned.fetch_add(1, Ordering::Relaxed) + 1;
        if meta.len() >= self.min_bytes {
            if let Ok(mut found) = self.found.lock() {
                found.push(LargeFile {
                    path,
                    bytes: meta.len(),
                    modified_ms: millis(meta.modified()),
                    accessed_ms: millis(meta.accessed()),
                });
            }
        }
        if scanned % PROGRESS_EVERY == 0 {
            let matched = self.found.lock().map(|f| f.len() as u64).unwrap_or(0);
            (self.on_progress)(LargeFilesProgress {
                scanned_files: scanned,
                matched,
            });
        }
    }
}

fn millis(time: std::io::Result<SystemTime>) -> Option<u64> {
    let since = time.ok()?.duration_since(UNIX_EPOCH).ok()?;
    u64::try_from(since.as_millis()).ok()
}
