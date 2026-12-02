//! Content-based duplicate finder (channel 7, PLAN.md step 5.3). Read-only.
//!
//! Pipeline: list files of at least 1 MB → group by size → hash the first 64 KB → hash the
//! whole file with BLAKE3. Only files whose full hash matches are reported, so two files are
//! never called duplicates because of their name or size alone. One copy per group is kept
//! (the oldest by default).

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read};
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

/// Files smaller than this are ignored (PLAN.md: ≥ 1 MB).
pub const MIN_BYTES: u64 = 1024 * 1024;
/// Size of the partial hash that filters out most same-size files cheaply.
pub const PARTIAL_BYTES: usize = 64 * 1024;
/// Folder names never entered (case-insensitive).
const SKIPPED_DIRS: [&str; 3] = ["AppData", "node_modules", ".git"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateFile {
    pub path: PathBuf,
    /// Last write, in milliseconds since the Unix epoch.
    #[specta(type = Option<specta_typescript::Number>)]
    pub modified_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateGroup {
    /// BLAKE3 of the content, hex.
    pub hash: String,
    /// Size of each copy.
    #[specta(type = specta_typescript::Number)]
    pub bytes: u64,
    /// Oldest first: the first one is the copy kept by default.
    pub files: Vec<DuplicateFile>,
}

impl DuplicateGroup {
    /// Space freed by removing every copy but one.
    pub fn wasted_bytes(&self) -> u64 {
        self.bytes * (self.files.len() as u64).saturating_sub(1)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DuplicatesScan {
    /// Largest waste first.
    pub groups: Vec<DuplicateGroup>,
    #[specta(type = specta_typescript::Number)]
    pub scanned_files: u64,
    /// Entries that could not be read.
    #[specta(type = specta_typescript::Number)]
    pub errors: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum DuplicatesPhase {
    Listing,
    Hashing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DuplicatesProgress {
    pub phase: DuplicatesPhase,
    #[specta(type = specta_typescript::Number)]
    pub done: u64,
    /// Files to hash (0 while listing).
    #[specta(type = specta_typescript::Number)]
    pub total: u64,
}

#[derive(Debug, Clone)]
struct Candidate {
    path: PathBuf,
    bytes: u64,
    modified: Option<SystemTime>,
}

/// Finds duplicate files of at least [`MIN_BYTES`] in `roots`. Roots inside another root are
/// scanned once; missing roots and reparse points are skipped.
pub fn find_duplicates(
    roots: &[PathBuf],
    cancel: &CancelToken,
    on_progress: &(dyn Fn(DuplicatesProgress) + Sync),
) -> Result<DuplicatesScan, ScanError> {
    let errors = AtomicU64::new(0);
    let listed = Mutex::new(Vec::new());
    for root in distinct_roots(roots) {
        list(&root, cancel, &listed, &errors);
    }
    if cancel.is_cancelled() {
        return Err(ScanError::Cancelled);
    }
    let listed = listed
        .into_inner()
        .map_err(|e| ScanError::Environment(e.to_string()))?;
    let scanned_files = listed.len() as u64;
    on_progress(DuplicatesProgress {
        phase: DuplicatesPhase::Listing,
        done: scanned_files,
        total: 0,
    });

    // 1. Same size.
    let same_size = groups_of_two_or_more(listed, |c| Some(c.bytes));
    let total = same_size.iter().map(|g| g.len() as u64).sum();
    let done = AtomicU64::new(0);
    let step = |n: u64| {
        let now = done.fetch_add(n, Ordering::Relaxed) + n;
        on_progress(DuplicatesProgress {
            phase: DuplicatesPhase::Hashing,
            done: now,
            total,
        });
    };

    // 2. Same first 64 KB, then 3. same full content. Each size group is handled in parallel.
    let groups: Vec<DuplicateGroup> = same_size
        .into_par_iter()
        .flat_map_iter(|group| {
            let n = group.len() as u64;
            let result = confirm(group, cancel, &errors);
            step(n);
            result
        })
        .collect();
    if cancel.is_cancelled() {
        return Err(ScanError::Cancelled);
    }

    let mut groups = groups;
    groups.sort_by(|a, b| {
        b.wasted_bytes()
            .cmp(&a.wasted_bytes())
            .then_with(|| a.hash.cmp(&b.hash))
    });
    Ok(DuplicatesScan {
        groups,
        scanned_files,
        errors: errors.into_inner(),
    })
}

fn confirm(group: Vec<Candidate>, cancel: &CancelToken, errors: &AtomicU64) -> Vec<DuplicateGroup> {
    let hashed = |c: &Candidate, partial: bool| -> Option<String> {
        if cancel.is_cancelled() {
            return None;
        }
        match hash_file(&c.path, partial) {
            Ok(h) => Some(h),
            Err(_) => {
                errors.fetch_add(1, Ordering::Relaxed);
                None
            }
        }
    };
    let bytes = group.first().map(|c| c.bytes).unwrap_or(0);
    // Small files are read whole by the partial hash already.
    let needs_full = bytes > PARTIAL_BYTES as u64;

    let mut out = Vec::new();
    for partial in groups_of_two_or_more(group, |c| hashed(c, true)) {
        let finals = if needs_full {
            groups_of_two_or_more_keyed(partial, |c| hashed(c, false))
        } else {
            groups_of_two_or_more_keyed(partial, |c| hashed(c, true))
        };
        for (hash, mut files) in finals {
            files.sort_by(|a, b| {
                a.modified
                    .cmp(&b.modified)
                    .then_with(|| a.path.cmp(&b.path))
            });
            out.push(DuplicateGroup {
                hash,
                bytes,
                files: files
                    .into_iter()
                    .map(|c| DuplicateFile {
                        path: c.path,
                        modified_ms: c.modified.and_then(millis),
                    })
                    .collect(),
            });
        }
    }
    out
}

fn groups_of_two_or_more<K: std::hash::Hash + Eq>(
    items: Vec<Candidate>,
    key: impl Fn(&Candidate) -> Option<K>,
) -> Vec<Vec<Candidate>> {
    groups_of_two_or_more_keyed(items, key)
        .into_iter()
        .map(|(_, g)| g)
        .collect()
}

fn groups_of_two_or_more_keyed<K: std::hash::Hash + Eq>(
    items: Vec<Candidate>,
    key: impl Fn(&Candidate) -> Option<K>,
) -> Vec<(K, Vec<Candidate>)> {
    let mut map: HashMap<K, Vec<Candidate>> = HashMap::new();
    for item in items {
        if let Some(k) = key(&item) {
            map.entry(k).or_default().push(item);
        }
    }
    map.into_iter().filter(|(_, g)| g.len() > 1).collect()
}

/// BLAKE3 of the first [`PARTIAL_BYTES`] (`partial`) or of the whole file, as hex.
pub fn hash_file(path: &Path, partial: bool) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    if partial {
        let mut buf = vec![0u8; PARTIAL_BYTES];
        let mut filled = 0;
        while filled < buf.len() {
            let n = file.read(&mut buf[filled..])?;
            if n == 0 {
                break;
            }
            filled += n;
        }
        hasher.update(&buf[..filled]);
    } else {
        io::copy(&mut file, &mut hasher)?;
    }
    Ok(hasher.finalize().to_hex().to_string())
}

/// Drops missing roots and roots inside another root, so no file is listed twice.
fn distinct_roots(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut canonical: Vec<PathBuf> = roots
        .iter()
        .filter_map(|r| {
            let meta = fs::symlink_metadata(r).ok()?;
            (meta.is_dir() && !is_reparse_point(&meta)).then(|| dunce::canonicalize(r).ok())?
        })
        .collect();
    canonical.sort();
    canonical.dedup();
    let all = canonical.clone();
    canonical
        .into_iter()
        .filter(|r| !all.iter().any(|other| other != r && r.starts_with(other)))
        .collect()
}

fn list(dir: &Path, cancel: &CancelToken, out: &Mutex<Vec<Candidate>>, errors: &AtomicU64) {
    if cancel.is_cancelled() {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        errors.fetch_add(1, Ordering::Relaxed);
        return;
    };
    let mut subdirs = Vec::new();
    let mut local = Vec::new();
    for entry in entries {
        let Ok(entry) = entry else {
            errors.fetch_add(1, Ordering::Relaxed);
            continue;
        };
        let Ok(meta) = entry.metadata() else {
            errors.fetch_add(1, Ordering::Relaxed);
            continue;
        };
        if is_reparse_point(&meta) {
            continue;
        }
        if meta.is_dir() {
            let name = entry.file_name();
            if !SKIPPED_DIRS
                .iter()
                .any(|s| s.eq_ignore_ascii_case(&name.to_string_lossy()))
            {
                subdirs.push(entry.path());
            }
        } else if meta.len() >= MIN_BYTES {
            local.push(Candidate {
                path: entry.path(),
                bytes: meta.len(),
                modified: meta.modified().ok(),
            });
        }
    }
    if let Ok(mut list) = out.lock() {
        list.extend(local);
    }
    subdirs
        .par_iter()
        .for_each(|sub| list(sub, cancel, out, errors));
}

fn millis(time: SystemTime) -> Option<u64> {
    let since = time.duration_since(UNIX_EPOCH).ok()?;
    u64::try_from(since.as_millis()).ok()
}
