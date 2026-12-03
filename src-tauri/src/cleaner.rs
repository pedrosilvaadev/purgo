//! Executes clean plans built by `plan.rs` (PLAN.md step 3.3).
//!
//! Every target was authorized when the plan was built; deletions go through the primitives in
//! `safety.rs`, which accept only authorized paths. System side effects (emptying the Recycle
//! Bin, running commands, stopping services, reading free space) are behind [`SystemOps`] so
//! tests never touch the real system.

use std::fs::Metadata;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::Serialize;
use specta::Type;

use crate::cancel::CancelToken;
use crate::categories::expand::wildcard_match;
use crate::categories::CleanMode;
use crate::plan::{Destination, StoredPlan, WorkItem, WorkKind};
use crate::progress::{instant_clock, ProgressTracker, EMIT_INTERVAL};
use crate::safety::{delete_tree, move_to_recycle_bin};

/// At most this many skipped entries are listed in a report; the rest are only counted.
pub const MAX_LISTED_SKIPS: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum SkipKind {
    /// In use by another program.
    Locked,
    AccessDenied,
    /// Could not be moved to the Recycle Bin.
    RecycleFailed,
    CommandFailed,
    Cancelled,
    Other,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SkipReason {
    pub category_id: Option<String>,
    pub path: Option<PathBuf>,
    pub kind: SkipKind,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CleanReport {
    pub plan_id: String,
    /// Bytes deleted permanently, summed item by item (shown to the user).
    #[specta(type = specta_typescript::Number)]
    pub freed_bytes: u64,
    /// Bytes moved to the Recycle Bin (they still use disk space until it is emptied).
    #[specta(type = specta_typescript::Number)]
    pub recycled_bytes: u64,
    /// Change of free space on the system drive during the cleanup (logged next to
    /// `freed_bytes`; other programs writing to the disk make it noisy).
    #[specta(type = specta_typescript::Number)]
    pub free_space_delta: Option<i64>,
    #[specta(type = specta_typescript::Number)]
    pub deleted: u64,
    pub skipped: Vec<SkipReason>,
    #[specta(type = specta_typescript::Number)]
    pub skipped_total: u64,
    pub dry_run: bool,
    pub cancelled: bool,
    pub categories: Vec<String>,
    pub destination: Destination,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CleanProgress {
    pub category_id: Option<String>,
    /// Translatable name of the current category (`None` for user-picked items).
    pub name_key: Option<String>,
    /// Name of the file or folder being deleted.
    pub current_name: Option<String>,
    pub step: CleanStep,
    /// Targets finished and total targets.
    pub done: u32,
    pub total: u32,
    #[specta(type = specta_typescript::Number)]
    pub freed_bytes: u64,
    /// Planned bytes already handled and planned bytes of the whole plan.
    #[specta(type = specta_typescript::Number)]
    pub bytes_done: u64,
    #[specta(type = specta_typescript::Number)]
    pub bytes_total: u64,
    #[specta(type = specta_typescript::Number)]
    pub files_done: u64,
}

/// What the cleaner is doing; only `Deleting` can be measured in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum CleanStep {
    Deleting,
    EmptyingBin,
    RunningCommand,
    StoppingService,
}

/// System side effects used by the cleaner.
pub trait SystemOps: Sync {
    /// Empties the Recycle Bin of all drives. Returns the bytes it held.
    fn empty_recycle_bin(&self) -> Result<u64, String>;
    /// Runs a command such as `docker system prune --force`.
    fn run_command(&self, command: &[String]) -> Result<(), String>;
    /// Stops a Windows service. Returns true if it was running and is now stopped.
    fn stop_service(&self, name: &str) -> bool;
    fn start_service(&self, name: &str);
    /// Free bytes on the system drive.
    fn free_space(&self) -> Option<u64>;
}

/// Runs a plan. Never fails as a whole: problems are reported per item in the report.
pub fn execute_plan(
    plan: &StoredPlan,
    ops: &dyn SystemOps,
    cancel: &CancelToken,
    on_progress: &(dyn Fn(CleanProgress) + Sync),
) -> CleanReport {
    execute_plan_with(
        plan,
        ops,
        cancel,
        on_progress,
        EMIT_INTERVAL,
        &instant_clock(),
    )
}

/// [`execute_plan`] with an explicit throttle interval and clock (for tests).
pub fn execute_plan_with(
    plan: &StoredPlan,
    ops: &dyn SystemOps,
    cancel: &CancelToken,
    on_progress: &(dyn Fn(CleanProgress) + Sync),
    interval: Duration,
    clock: &(dyn Fn() -> Duration + Sync),
) -> CleanReport {
    let dry_run = plan.summary.dry_run;
    let mut report = CleanReport {
        plan_id: plan.summary.id.clone(),
        freed_bytes: 0,
        recycled_bytes: 0,
        free_space_delta: None,
        deleted: 0,
        skipped: Vec::new(),
        skipped_total: 0,
        dry_run,
        cancelled: false,
        categories: plan
            .work
            .iter()
            .filter_map(|w| w.category_id.clone())
            .collect(),
        destination: plan.summary.destination,
    };

    let free_before = if dry_run { None } else { ops.free_space() };
    let total: u32 = plan
        .work
        .iter()
        .map(|w| u32::try_from(w.targets.len().max(1)).unwrap_or(u32::MAX))
        .sum();
    let progress = ProgressTracker::new(
        total,
        plan.summary.total_bytes,
        interval,
        clock,
        on_progress,
    );

    // Plan items are summarized in the same order as the work items.
    for (index, item) in plan.work.iter().enumerate() {
        if cancel.is_cancelled() {
            report.cancelled = true;
            break;
        }
        let name_key = plan
            .summary
            .items
            .get(index)
            .and_then(|s| s.name_key.as_deref());
        progress.begin_item(item.category_id.as_deref(), name_key, None);
        run_item(item, ops, dry_run, cancel, &mut report, &progress);
    }
    if cancel.is_cancelled() {
        report.cancelled = true;
    }
    progress.finish();

    if let (Some(before), Some(after)) = (free_before, ops.free_space()) {
        report.free_space_delta = Some(
            i64::try_from(after).unwrap_or(i64::MAX) - i64::try_from(before).unwrap_or(i64::MAX),
        );
    }
    report
}

fn run_item(
    item: &WorkItem,
    ops: &dyn SystemOps,
    dry_run: bool,
    cancel: &CancelToken,
    report: &mut CleanReport,
    progress: &ProgressTracker,
) {
    let (mode, min_age, exclude, command, services) = match &item.kind {
        WorkKind::Category {
            mode,
            min_age,
            exclude,
            command,
            stop_services,
            ..
        } => (
            *mode,
            *min_age,
            exclude.as_slice(),
            command.as_slice(),
            stop_services.as_slice(),
        ),
        WorkKind::User(_) => (CleanMode::Files, None, &[][..], &[][..], &[][..]),
    };

    match mode {
        CleanMode::RecycleBin => {
            progress.begin_target(None, 0, report.freed_bytes);
            if !dry_run {
                progress.set_step(CleanStep::EmptyingBin);
                match ops.empty_recycle_bin() {
                    Ok(bytes) => report.freed_bytes += bytes,
                    Err(msg) => skip(report, item, None, SkipKind::Other, msg),
                }
            }
            progress.end_target(report.freed_bytes);
            return;
        }
        CleanMode::Command => {
            progress.begin_target(None, 0, report.freed_bytes);
            if !dry_run && !command.is_empty() {
                progress.set_step(CleanStep::RunningCommand);
                if let Err(msg) = ops.run_command(command) {
                    skip(report, item, None, SkipKind::CommandFailed, msg);
                }
            }
            progress.end_target(report.freed_bytes);
            return;
        }
        CleanMode::Contents | CleanMode::Files => {}
    }

    let stopped: Vec<&String> = if dry_run || services.is_empty() {
        Vec::new()
    } else {
        progress.set_step(CleanStep::StoppingService);
        let stopped = services.iter().filter(|s| ops.stop_service(s)).collect();
        progress.set_step(CleanStep::Deleting);
        stopped
    };

    let cutoff = min_age.and_then(|age| SystemTime::now().checked_sub(age));
    let keep = |path: &Path, meta: &Metadata| keep_entry(path, meta, cutoff, exclude);

    for target in &item.targets {
        if cancel.is_cancelled() {
            break;
        }
        let name = target
            .item
            .as_path()
            .file_name()
            .map(|n| n.to_string_lossy().into_owned());
        progress.begin_target(name.as_deref(), target.bytes, report.freed_bytes);
        if dry_run {
            report.freed_bytes += target.bytes;
            report.deleted += target.files;
            progress.add_files(target.files);
            progress.end_target(report.freed_bytes);
            continue;
        }
        match item.destination {
            Destination::RecycleBin => match move_to_recycle_bin(&target.item) {
                Ok(()) => {
                    report.recycled_bytes += target.bytes;
                    report.deleted += target.files.max(1);
                    progress.add_files(target.files.max(1));
                }
                Err(err) => skip(
                    report,
                    item,
                    Some(target.item.as_path()),
                    SkipKind::RecycleFailed,
                    err.to_string(),
                ),
            },
            Destination::Permanent => {
                // Catalog targets are children of a category folder: remove them entirely.
                // User-picked node_modules are removed with their folder as well.
                let outcome = delete_tree(&target.item, true, &keep, cancel, &|bytes, files| {
                    progress.files_removed(bytes, files)
                });
                report.freed_bytes += outcome.freed_bytes;
                report.deleted += outcome.deleted_files;
                for (path, err) in outcome.failures {
                    let kind = classify(&err);
                    skip(report, item, Some(&path), kind, err.to_string());
                }
            }
        }
        progress.end_target(report.freed_bytes);
    }
    if item.targets.is_empty() {
        progress.begin_target(None, 0, report.freed_bytes);
        progress.end_target(report.freed_bytes);
    }

    for service in stopped {
        ops.start_service(service);
    }
}

fn keep_entry(
    path: &Path,
    meta: &Metadata,
    cutoff: Option<SystemTime>,
    exclude: &[String],
) -> bool {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy())
        .unwrap_or_default();
    if exclude.iter().any(|p| wildcard_match(p, &name)) {
        return true;
    }
    match (cutoff, meta.is_file(), meta.modified()) {
        (Some(cutoff), true, Ok(modified)) => modified > cutoff,
        _ => false,
    }
}

fn classify(err: &std::io::Error) -> SkipKind {
    const ERROR_SHARING_VIOLATION: i32 = 32;
    const ERROR_LOCK_VIOLATION: i32 = 33;
    match err.raw_os_error() {
        Some(ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION) => SkipKind::Locked,
        _ if err.kind() == std::io::ErrorKind::PermissionDenied => SkipKind::AccessDenied,
        _ => SkipKind::Other,
    }
}

fn skip(
    report: &mut CleanReport,
    item: &WorkItem,
    path: Option<&Path>,
    kind: SkipKind,
    message: String,
) {
    report.skipped_total += 1;
    if report.skipped.len() < MAX_LISTED_SKIPS {
        report.skipped.push(SkipReason {
            category_id: item.category_id.clone(),
            path: path.map(Path::to_path_buf),
            kind,
            message,
        });
    }
}

/// The real system: Win32 Recycle Bin and disk APIs, `sc.exe` for services.
pub struct WindowsOps;

impl SystemOps for WindowsOps {
    fn empty_recycle_bin(&self) -> Result<u64, String> {
        empty_recycle_bin()
    }

    fn run_command(&self, command: &[String]) -> Result<(), String> {
        let (program, args) = command.split_first().ok_or("empty command")?;
        let output = std::process::Command::new(program)
            .args(args)
            .output()
            .map_err(|e| e.to_string())?;
        if output.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
        }
    }

    fn stop_service(&self, name: &str) -> bool {
        let running = std::process::Command::new("sc.exe")
            .args(["query", name])
            .output()
            .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("RUNNING"));
        running
            && std::process::Command::new("sc.exe")
                .args(["stop", name])
                .output()
                .is_ok_and(|o| o.status.success())
            && {
                // Give the service a moment to release its files.
                std::thread::sleep(Duration::from_secs(2));
                true
            }
    }

    fn start_service(&self, name: &str) {
        let _ = std::process::Command::new("sc.exe")
            .args(["start", name])
            .output();
    }

    fn free_space(&self) -> Option<u64> {
        crate::disk::system_drive_usage().map(|u| u.free_bytes)
    }
}

#[cfg(windows)]
fn empty_recycle_bin() -> Result<u64, String> {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::{
        SHEmptyRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND,
    };

    use crate::recycle_bin::SystemRecycleBin;
    use crate::scanner::categories::RecycleBinProbe;

    let before = SystemRecycleBin.size().map_or(0, |(bytes, _)| bytes);
    // SAFETY: a null window handle and a null root path (all drives) are documented values.
    unsafe {
        SHEmptyRecycleBinW(
            None,
            PCWSTR::null(),
            SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
        )
    }
    .or_else(|e| {
        // Emptying an already empty bin reports an error on some Windows versions.
        if before == 0 {
            Ok(())
        } else {
            Err(e.to_string())
        }
    })?;
    Ok(before)
}

#[cfg(not(windows))]
fn empty_recycle_bin() -> Result<u64, String> {
    Err("not supported".into())
}
