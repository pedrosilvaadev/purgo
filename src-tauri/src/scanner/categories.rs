//! Scans every catalog category in parallel (read-only).

use std::path::PathBuf;
use std::sync::Mutex;

use rayon::prelude::*;
use serde::Serialize;
use specta::Type;

use super::size::{dir_size, SizeOptions, SizeResult};
use super::ScanError;
use crate::cancel::CancelToken;
use crate::categories::expand::EnvVars;
use crate::categories::{Catalog, Category, CleanMode, Group, Risk, ScanLevel};
use crate::processes::ProcessSnapshot;

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CategoryResult {
    pub id: String,
    pub group: Group,
    pub name_key: String,
    pub note_key: Option<String>,
    pub mode: CleanMode,
    #[specta(type = specta_typescript::Number)]
    pub bytes: u64,
    #[specta(type = specta_typescript::Number)]
    pub files: u64,
    /// Entries that could not be read during the scan.
    #[specta(type = specta_typescript::Number)]
    pub errors: u64,
    pub paths: Vec<PathBuf>,
    /// Whether the category starts checked. Always false when an owning app is running.
    pub default_checked: bool,
    pub requires_admin: bool,
    pub blocked_by_process: Option<String>,
    pub auto_safe: bool,
    pub risk: Risk,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScanProgress {
    pub category_id: String,
    #[specta(type = specta_typescript::Number)]
    pub bytes: u64,
    #[specta(type = specta_typescript::Number)]
    pub files: u64,
    /// Categories finished so far, including this one.
    pub done: u32,
    pub total: u32,
}

/// Reports the size of the Recycle Bin. Injected so tests never touch the real one.
pub trait RecycleBinProbe: Sync {
    fn size(&self) -> Option<(u64, u64)>;
}

/// Scans the categories included at `level`. `on_progress` is called once per scanned category,
/// from worker threads, with a strictly increasing `done` counter. The level only chooses what is
/// scanned; it does not change what the cleaner is allowed to delete.
pub fn scan_categories(
    catalog: &Catalog,
    level: ScanLevel,
    env: &EnvVars,
    recycle_bin: &dyn RecycleBinProbe,
    processes: &ProcessSnapshot,
    cancel: &CancelToken,
    on_progress: &(dyn Fn(ScanProgress) + Sync),
) -> Result<Vec<CategoryResult>, ScanError> {
    let selected: Vec<&Category> = catalog
        .categories
        .iter()
        .filter(|c| level.includes(c.risk))
        .collect();
    let total = u32::try_from(selected.len()).unwrap_or(u32::MAX);
    let done = Mutex::new(0u32);

    let mut results: Vec<CategoryResult> = selected
        .par_iter()
        .map(|category| {
            let result = scan_one(category, env, recycle_bin, processes, cancel);
            // Holding the lock while emitting keeps `done` in order for the listener.
            if let Ok(mut done) = done.lock() {
                *done += 1;
                on_progress(ScanProgress {
                    category_id: result.id.clone(),
                    bytes: result.bytes,
                    files: result.files,
                    done: *done,
                    total,
                });
            }
            result
        })
        .collect();

    if cancel.is_cancelled() {
        return Err(ScanError::Cancelled);
    }
    results.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.id.cmp(&b.id)));
    Ok(results)
}

fn scan_one(
    category: &Category,
    env: &EnvVars,
    recycle_bin: &dyn RecycleBinProbe,
    processes: &ProcessSnapshot,
    cancel: &CancelToken,
) -> CategoryResult {
    let blocked_by_process = processes
        .running(&category.process_names)
        .into_iter()
        .next();

    let (paths, totals) = match category.mode {
        CleanMode::Contents | CleanMode::Files => {
            let paths = category.resolve_paths(env);
            let opts = SizeOptions {
                min_age: category.min_age,
                exclude: category.exclude.clone(),
            };
            let totals = paths
                .iter()
                .filter_map(|p| dir_size(p, &opts, cancel).ok())
                .fold(SizeResult::default(), SizeResult::merge);
            (paths, totals)
        }
        CleanMode::RecycleBin => {
            let (bytes, files) = recycle_bin.size().unwrap_or((0, 0));
            let totals = SizeResult {
                bytes,
                files,
                ..SizeResult::default()
            };
            (Vec::new(), totals)
        }
        // Commands report their own usage (e.g. `docker system df`) when the user opens them.
        CleanMode::Command => (Vec::new(), SizeResult::default()),
    };

    CategoryResult {
        id: category.id.clone(),
        group: category.group,
        name_key: category.name_key.clone(),
        note_key: category.note_key.clone(),
        mode: category.mode,
        bytes: totals.bytes,
        files: totals.files,
        errors: totals.errors,
        paths,
        default_checked: category.default_checked && blocked_by_process.is_none(),
        requires_admin: category.requires_admin,
        blocked_by_process,
        auto_safe: category.auto_safe,
        risk: category.risk,
    }
}
