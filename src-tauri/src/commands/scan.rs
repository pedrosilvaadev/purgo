use std::path::PathBuf;
use std::time::SystemTime;

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Emitter, State};

use super::{AppState, CommandError};
use crate::cancel::CancelToken;
use crate::categories::expand::EnvVars;
use crate::categories::{CatalogError, ScanLevel};
use crate::processes::ProcessSnapshot;
use crate::recycle_bin::SystemRecycleBin;
use crate::safety::{known_folder_path, KnownFolder};
use crate::scanner::categories::{self, CategoryResult, ScanProgress};
use crate::scanner::children::{self, CategoryChildren, ChildrenError};
use crate::scanner::duplicates::{self, DuplicatesProgress, DuplicatesScan};
use crate::scanner::large_files::{self, LargeFilesProgress, LargeFilesScan};
use crate::scanner::node_modules::{self, NodeModulesProgress, NodeModulesScan};
use crate::scanner::tree::{self, DiskTree};
use crate::scanner::ScanError;

pub const PROGRESS_EVENT: &str = "scan://progress";
pub const DONE_EVENT: &str = "scan://done";
pub const LARGE_FILES_PROGRESS_EVENT: &str = "large-files://progress";
pub const NODE_MODULES_PROGRESS_EVENT: &str = "node-modules://progress";
pub const DUPLICATES_PROGRESS_EVENT: &str = "duplicates://progress";

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScanDone {
    #[specta(type = specta_typescript::Number)]
    pub total_bytes: u64,
    pub categories: u32,
    /// Catalog entries that failed validation and were left out of the scan.
    pub catalog_errors: Vec<CatalogError>,
}

/// Scans the categories included at `level` (read-only) and emits `scan://progress` per category
/// and `scan://done` at the end. Only one scan runs at a time.
#[tauri::command]
#[specta::specta]
pub async fn scan_categories(
    app: AppHandle,
    state: State<'_, AppState>,
    level: ScanLevel,
) -> Result<Vec<CategoryResult>, CommandError> {
    let cancel = claim_scan_slot(&state)?;
    // A new category scan replaces the results, so listings of the old ones are stale.
    cancel_children(&state);

    let catalog = state.catalog.clone();
    let emitter = app.clone();
    let worker_cancel = cancel.clone();
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        let env = EnvVars::from_process()
            .ok_or_else(|| ScanError::Environment("missing profile variables".into()))?;
        let on_progress = |progress: ScanProgress| {
            if let Err(err) = emitter.emit(PROGRESS_EVENT, progress) {
                report_emit_error(&err);
            }
        };
        let processes = ProcessSnapshot::capture();
        categories::scan_categories(
            &catalog,
            level,
            &env,
            &SystemRecycleBin,
            &processes,
            &worker_cancel,
            &on_progress,
        )
    })
    .await;

    release_scan_slot(&state);

    let results = match outcome {
        Ok(Ok(results)) => results,
        Ok(Err(ScanError::Cancelled)) => return Err(CommandError::Cancelled),
        Ok(Err(ScanError::Environment(msg))) => return Err(CommandError::Environment(msg)),
        Ok(Err(other)) => return Err(CommandError::Internal(other.to_string())),
        Err(join) => return Err(CommandError::Internal(join.to_string())),
    };

    let done = ScanDone {
        total_bytes: results.iter().map(|r| r.bytes).sum(),
        categories: u32::try_from(results.len()).unwrap_or(u32::MAX),
        catalog_errors: state.catalog.errors.clone(),
    };
    if let Err(err) = app.emit(DONE_EVENT, done) {
        report_emit_error(&err);
    }
    Ok(results)
}

/// Finds files of at least `min_mb` megabytes in the user profile (read-only), skipping
/// `AppData`, `node_modules` and `.git`. Emits `large-files://progress`. Shares the scan slot
/// with [`scan_categories`]: only one scan runs at a time and `cancel_scan` stops either.
#[tauri::command]
#[specta::specta]
pub async fn find_large_files(
    app: AppHandle,
    state: State<'_, AppState>,
    min_mb: u32,
) -> Result<LargeFilesScan, CommandError> {
    let root = state
        .env
        .as_ref()
        .map(|e| e.user_profile.clone())
        .ok_or_else(|| CommandError::Environment("missing profile variables".into()))?;
    let cancel = claim_scan_slot(&state)?;
    let worker_cancel = cancel.clone();
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        let on_progress = |progress: LargeFilesProgress| {
            if let Err(err) = app.emit(LARGE_FILES_PROGRESS_EVENT, progress) {
                report_emit_error(&err);
            }
        };
        large_files::find_large_files(
            &root,
            u64::from(min_mb) * 1024 * 1024,
            &worker_cancel,
            &on_progress,
        )
    })
    .await;
    release_scan_slot(&state);

    match outcome {
        Ok(Ok(scan)) => Ok(scan),
        Ok(Err(ScanError::Cancelled)) => Err(CommandError::Cancelled),
        Ok(Err(other)) => Err(CommandError::Internal(other.to_string())),
        Err(join) => Err(CommandError::Internal(join.to_string())),
    }
}

/// Finds every top-level `node_modules` in the user profile (read-only) and marks those whose
/// project was not used for `min_age_days` as stale. Emits `node-modules://progress`. Shares
/// the scan slot with the other scans.
#[tauri::command]
#[specta::specta]
pub async fn find_node_modules(
    app: AppHandle,
    state: State<'_, AppState>,
    min_age_days: u32,
) -> Result<NodeModulesScan, CommandError> {
    let root = state
        .env
        .as_ref()
        .map(|e| e.user_profile.clone())
        .ok_or_else(|| CommandError::Environment("missing profile variables".into()))?;
    let cancel = claim_scan_slot(&state)?;
    let worker_cancel = cancel.clone();
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        let on_progress = |progress: NodeModulesProgress| {
            if let Err(err) = app.emit(NODE_MODULES_PROGRESS_EVENT, progress) {
                report_emit_error(&err);
            }
        };
        node_modules::find_node_modules(
            &root,
            min_age_days,
            SystemTime::now(),
            &worker_cancel,
            &on_progress,
        )
    })
    .await;
    release_scan_slot(&state);

    match outcome {
        Ok(Ok(scan)) => Ok(scan),
        Ok(Err(ScanError::Cancelled)) => Err(CommandError::Cancelled),
        Ok(Err(other)) => Err(CommandError::Internal(other.to_string())),
        Err(join) => Err(CommandError::Internal(join.to_string())),
    }
}

/// Finds duplicate files (at least 1 MB, same full BLAKE3 hash) in Downloads, Documents and
/// Desktop (their current, possibly redirected, location) plus `extra_folders`. Read-only.
/// Emits `duplicates://progress`. Shares the scan slot with the other scans.
#[tauri::command]
#[specta::specta]
pub async fn find_duplicates(
    app: AppHandle,
    state: State<'_, AppState>,
    extra_folders: Vec<PathBuf>,
) -> Result<DuplicatesScan, CommandError> {
    let profile = state
        .env
        .as_ref()
        .map(|e| e.user_profile.clone())
        .ok_or_else(|| CommandError::Environment("missing profile variables".into()))?;
    let mut roots: Vec<PathBuf> = [
        (KnownFolder::Downloads, "Downloads"),
        (KnownFolder::Documents, "Documents"),
        (KnownFolder::Desktop, "Desktop"),
    ]
    .into_iter()
    .map(|(folder, fallback)| known_folder_path(folder).unwrap_or_else(|| profile.join(fallback)))
    .collect();
    roots.extend(extra_folders.into_iter().filter(|p| p.is_absolute()));

    let cancel = claim_scan_slot(&state)?;
    let worker_cancel = cancel.clone();
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        let on_progress = |progress: DuplicatesProgress| {
            if let Err(err) = app.emit(DUPLICATES_PROGRESS_EVENT, progress) {
                report_emit_error(&err);
            }
        };
        duplicates::find_duplicates(&roots, &worker_cancel, &on_progress)
    })
    .await;
    release_scan_slot(&state);

    match outcome {
        Ok(Ok(scan)) => Ok(scan),
        Ok(Err(ScanError::Cancelled)) => Err(CommandError::Cancelled),
        Ok(Err(other)) => Err(CommandError::Internal(other.to_string())),
        Err(join) => Err(CommandError::Internal(join.to_string())),
    }
}

/// Builds the disk map of `path` (the user profile when `None`), `depth` levels deep (1 to 6).
/// Read-only. Only local disk paths are accepted: UNC and device paths are refused before any
/// file system call. Shares the scan slot with the other scans.
#[tauri::command]
#[specta::specta]
pub async fn build_tree(
    state: State<'_, AppState>,
    path: Option<PathBuf>,
    depth: u32,
) -> Result<DiskTree, CommandError> {
    let root = match path {
        Some(path) => path,
        None => state
            .env
            .as_ref()
            .map(|e| e.user_profile.clone())
            .ok_or_else(|| CommandError::Environment("missing profile variables".into()))?,
    };
    if !is_local_disk_path(&root) {
        return Err(CommandError::Plan(
            "only local disk paths can be mapped".into(),
        ));
    }
    let cancel = claim_scan_slot(&state)?;
    let worker_cancel = cancel.clone();
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        tree::build_tree(&root, depth, &worker_cancel)
    })
    .await;
    release_scan_slot(&state);

    match outcome {
        Ok(Ok(tree)) => Ok(tree),
        Ok(Err(ScanError::Cancelled)) => Err(CommandError::Cancelled),
        Ok(Err(other)) => Err(CommandError::Internal(other.to_string())),
        Err(join) => Err(CommandError::Internal(join.to_string())),
    }
}

/// An absolute path on a local drive letter, plain or verbatim (`C:` style, not UNC or device).
pub fn is_local_disk_path(path: &std::path::Path) -> bool {
    use std::path::{Component, Prefix};
    path.is_absolute()
        && matches!(
            path.components().next(),
            Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
        )
}

/// Lists what a Contents-mode category would clean, one entry per direct child of its folders.
/// Read-only. Entries the safety rules would refuse are left out, and sizes follow the
/// category's own age and exclusion rules. Cancelled together with the scan.
#[tauri::command]
#[specta::specta]
pub async fn list_category_children(
    state: State<'_, AppState>,
    category_id: String,
) -> Result<CategoryChildren, CommandError> {
    let env = state
        .env
        .clone()
        .ok_or_else(|| CommandError::Environment("missing profile variables".into()))?;
    let authorizer = state
        .authorizer
        .clone()
        .ok_or_else(|| CommandError::Environment("cannot build safety rules".into()))?;
    let catalog = state.catalog.clone();
    let cancel = state
        .children_cancel
        .lock()
        .map_err(|e| CommandError::Internal(e.to_string()))?
        .clone();

    tauri::async_runtime::spawn_blocking(move || {
        let category = catalog
            .get(&category_id)
            .ok_or(ChildrenError::UnknownCategory(category_id))?;
        children::list_category_children(category, &env, &authorizer, &cancel)
    })
    .await
    .map_err(|e| CommandError::Internal(e.to_string()))?
    .map_err(|err| match err {
        ChildrenError::Cancelled => CommandError::Cancelled,
        other => CommandError::Plan(other.to_string()),
    })
}

/// Stops the category listings in flight; later ones start with a fresh token.
fn cancel_children(state: &AppState) {
    if let Ok(mut token) = state.children_cancel.lock() {
        token.cancel();
        *token = CancelToken::new();
    }
}

fn claim_scan_slot(state: &AppState) -> Result<CancelToken, CommandError> {
    let cancel = CancelToken::new();
    let mut slot = state
        .scan_cancel
        .lock()
        .map_err(|e| CommandError::Internal(e.to_string()))?;
    if slot.is_some() {
        return Err(CommandError::Busy("a scan is already running".into()));
    }
    *slot = Some(cancel.clone());
    Ok(cancel)
}

fn release_scan_slot(state: &AppState) {
    if let Ok(mut slot) = state.scan_cancel.lock() {
        *slot = None;
    }
}

/// Cancels the running scan, if any. Returns whether a scan was running.
#[tauri::command]
#[specta::specta]
pub fn cancel_scan(state: State<'_, AppState>) -> Result<bool, CommandError> {
    let slot = state
        .scan_cancel
        .lock()
        .map_err(|e| CommandError::Internal(e.to_string()))?;
    let running = slot.as_ref().map(CancelToken::cancel).is_some();
    drop(slot);
    // Listings belong to the category scan results: they stop with a running scan only.
    if running {
        cancel_children(&state);
    }
    Ok(running)
}

fn report_emit_error(err: &tauri::Error) {
    eprintln!("failed to emit scan event: {err}");
}

#[cfg(test)]
mod tests {
    use super::is_local_disk_path;
    use std::path::Path;

    #[cfg(windows)]
    #[test]
    fn only_local_drive_paths_can_be_mapped() {
        for ok in [r"C:\", r"C:\Users\me", r"\\?\D:\data"] {
            assert!(is_local_disk_path(Path::new(ok)), "{ok}");
        }
        for bad in [
            r"\server\share",
            r"\\server\share",
            r"\\?\UNC\server\share",
            r"\\.\PhysicalDrive0",
            r"relative\path",
            r"C:relative",
        ] {
            assert!(!is_local_disk_path(Path::new(bad)), "{bad}");
        }
    }
}
