//! Parallel directory size calculation (see ADR 0002).
//!
//! The walker never follows reparse points (junctions, symbolic links, cloud placeholders) and
//! never fails because of a single unreadable entry: access errors are counted instead.

use std::fs::{self, Metadata};
use std::path::Path;
use std::sync::OnceLock;
use std::time::{Duration, SystemTime};

use rayon::prelude::*;
use serde::Serialize;

use super::ScanError;
use crate::cancel::CancelToken;
use crate::categories::expand::wildcard_match;

#[derive(Debug, Clone, Default)]
pub struct SizeOptions {
    /// Files modified more recently than this are not counted (they are reported in
    /// `skipped_recent`). Used by categories with `minAgeHours`.
    pub min_age: Option<Duration>,
    /// File or folder names (`*` wildcards allowed) skipped at any depth.
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SizeResult {
    pub bytes: u64,
    pub files: u64,
    /// Entries that could not be read (access denied, removed during the scan...).
    pub errors: u64,
    /// Reparse points found and not followed.
    pub reparse_points: u64,
    /// Files skipped because they are newer than `SizeOptions::min_age`.
    pub skipped_recent: u64,
}

impl SizeResult {
    pub fn merge(self, other: Self) -> Self {
        Self {
            bytes: self.bytes + other.bytes,
            files: self.files + other.files,
            errors: self.errors + other.errors,
            reparse_points: self.reparse_points + other.reparse_points,
            skipped_recent: self.skipped_recent + other.skipped_recent,
        }
    }
}

/// Environment variable that overrides the size of the I/O pool (used by benchmarks).
pub const IO_THREADS_VAR: &str = "PURGO_IO_THREADS";
/// The I/O pool has this many threads per logical core unless overridden (see ADR 0011).
const IO_THREADS_PER_CORE: usize = 4;
const MAX_IO_THREADS: usize = 128;

/// Number of threads of the directory walk pool.
pub fn io_threads() -> usize {
    let cores = std::thread::available_parallelism().map_or(4, std::num::NonZero::get);
    std::env::var(IO_THREADS_VAR)
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .filter(|n| *n > 0)
        .unwrap_or(cores * IO_THREADS_PER_CORE)
        .min(MAX_IO_THREADS)
}

/// Dedicated pool for directory enumeration. Enumerating a directory blocks on the disk, so on a
/// cold cache a pool sized for the CPU leaves the SSD queue almost empty. `None` if the pool
/// could not be built; callers then use the global pool.
fn io_pool() -> Option<&'static rayon::ThreadPool> {
    static POOL: OnceLock<Option<rayon::ThreadPool>> = OnceLock::new();
    POOL.get_or_init(|| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(io_threads())
            .thread_name(|i| format!("purgo-io-{i}"))
            .build()
            .ok()
    })
    .as_ref()
}

/// Measures a file or directory tree.
///
/// Returns an error if `path` itself cannot be read, is a reparse point, or if the scan is
/// cancelled. Errors on entries below `path` are counted in [`SizeResult::errors`].
pub fn dir_size(
    path: &Path,
    opts: &SizeOptions,
    cancel: &CancelToken,
) -> Result<SizeResult, ScanError> {
    let meta = fs::symlink_metadata(path).map_err(|source| ScanError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    if is_reparse_point(&meta) {
        return Err(ScanError::ReparsePoint(path.to_path_buf()));
    }

    let cutoff = opts
        .min_age
        .and_then(|age| SystemTime::now().checked_sub(age));

    let result = if meta.is_dir() {
        match io_pool() {
            Some(pool) => pool.install(|| walk(path, cutoff, &opts.exclude, cancel)),
            None => walk(path, cutoff, &opts.exclude, cancel),
        }
    } else {
        let mut single = SizeResult::default();
        count_file(&meta, cutoff, &mut single);
        single
    };

    if cancel.is_cancelled() {
        return Err(ScanError::Cancelled);
    }
    Ok(result)
}

fn walk(
    dir: &Path,
    cutoff: Option<SystemTime>,
    exclude: &[String],
    cancel: &CancelToken,
) -> SizeResult {
    let mut local = SizeResult::default();
    if cancel.is_cancelled() {
        return local;
    }

    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => {
            local.errors += 1;
            return local;
        }
    };

    let mut subdirs = Vec::new();
    for entry in entries {
        let Ok(entry) = entry else {
            local.errors += 1;
            continue;
        };
        if is_excluded(&entry.file_name().to_string_lossy(), exclude) {
            continue;
        }
        // On Windows this reuses the FindNextFileW data: no extra system call.
        let Ok(meta) = entry.metadata() else {
            local.errors += 1;
            continue;
        };
        if is_reparse_point(&meta) {
            local.reparse_points += 1;
        } else if meta.is_dir() {
            subdirs.push(entry.path());
        } else {
            count_file(&meta, cutoff, &mut local);
        }
    }

    subdirs
        .par_iter()
        .map(|sub| walk(sub, cutoff, exclude, cancel))
        .reduce(SizeResult::default, SizeResult::merge)
        .merge(local)
}

fn is_excluded(name: &str, exclude: &[String]) -> bool {
    exclude.iter().any(|pattern| wildcard_match(pattern, name))
}

fn count_file(meta: &Metadata, cutoff: Option<SystemTime>, acc: &mut SizeResult) {
    if let (Some(cutoff), Ok(modified)) = (cutoff, meta.modified()) {
        if modified > cutoff {
            acc.skipped_recent += 1;
            return;
        }
    }
    acc.bytes += meta.len();
    acc.files += 1;
}

/// True for junctions, symbolic links and any other reparse point (OneDrive placeholders,
/// deduplicated files...). Also used by the safety module.
#[cfg(windows)]
pub(crate) fn is_reparse_point(meta: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
pub(crate) fn is_reparse_point(meta: &Metadata) -> bool {
    meta.file_type().is_symlink()
}
