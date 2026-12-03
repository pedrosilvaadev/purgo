use tauri::State;

use super::{AppState, CommandError, DryRunState};
use crate::cancel::CancelToken;
use crate::history::{plan_paths, HistoryEntry};
use crate::plan::{self, CleanPlan, CleanSelection, PlanContext, PlanError};
use crate::processes::ProcessSnapshot;

/// Builds a validated clean plan for the selection. Returns a summary and an id; the paths to
/// delete stay in the backend.
#[tauri::command]
#[specta::specta]
pub async fn build_clean_plan(
    state: State<'_, AppState>,
    selection: CleanSelection,
) -> Result<CleanPlan, CommandError> {
    let env = state
        .env
        .clone()
        .ok_or_else(|| CommandError::Environment("missing profile variables".into()))?;
    let authorizer = state
        .authorizer
        .clone()
        .ok_or_else(|| CommandError::Environment("cannot build safety rules".into()))?;
    let catalog = state.catalog.clone();
    let dry_run = state.dry_run.lock().map(|d| d.enabled).unwrap_or(true);
    let elevated = state.elevated;

    let stored = tauri::async_runtime::spawn_blocking(move || {
        let processes = ProcessSnapshot::capture();
        let cancel = CancelToken::new();
        plan::build_clean_plan(
            &selection,
            &PlanContext {
                catalog: &catalog,
                env: &env,
                authorizer: &authorizer,
                processes: &processes,
                dry_run,
                elevated,
                cancel: &cancel,
            },
        )
    })
    .await
    .map_err(|e| CommandError::Internal(e.to_string()))?
    .map_err(plan_error)?;

    let summary = stored.summary.clone();
    state.plans.insert(stored);
    Ok(summary)
}

pub(crate) fn plan_error(err: PlanError) -> CommandError {
    match err {
        PlanError::Cancelled => CommandError::Cancelled,
        PlanError::ExclusionMismatch => CommandError::ExclusionMismatch,
        other => CommandError::Plan(other.to_string()),
    }
}

pub const CLEAN_PROGRESS_EVENT: &str = "clean://progress";

/// Executes a plan previously returned by `build_clean_plan`. Unknown, expired or already
/// executed plans are refused. Emits `clean://progress` per target.
#[tauri::command]
#[specta::specta]
pub async fn execute_clean_plan(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    plan_id: String,
) -> Result<crate::cleaner::CleanReport, CommandError> {
    use tauri::Emitter;

    let plan = state.plans.take(&plan_id).map_err(plan_error)?;
    let cancel = CancelToken::new();
    {
        let mut slot = state
            .clean_cancel
            .lock()
            .map_err(|e| CommandError::Internal(e.to_string()))?;
        if slot.is_some() {
            return Err(CommandError::Busy("a cleanup is already running".into()));
        }
        *slot = Some(cancel.clone());
    }

    let verbose = state.verbose_log.lock().map(|v| *v).unwrap_or(false);
    let paths = verbose.then(|| plan_paths(&plan));
    let emitter = app.clone();
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        crate::cleaner::execute_plan(&plan, &crate::cleaner::WindowsOps, &cancel, &|progress| {
            if let Err(err) = emitter.emit(CLEAN_PROGRESS_EVENT, progress) {
                eprintln!("failed to emit clean event: {err}");
            }
        })
    })
    .await;

    if let Ok(mut slot) = state.clean_cancel.lock() {
        *slot = None;
    }
    let report = outcome.map_err(|e| CommandError::Internal(e.to_string()))?;

    if let Some(history) = &state.history {
        let entry = HistoryEntry::from_report(&report, std::time::SystemTime::now(), paths);
        if let Err(err) = history.append(&entry) {
            eprintln!("failed to write {}: {err}", history.path().display());
        }
    }
    Ok(report)
}

/// Current simulation mode.
#[tauri::command]
#[specta::specta]
pub fn get_dry_run(state: State<'_, AppState>) -> Result<DryRunState, CommandError> {
    state
        .dry_run
        .lock()
        .map(|d| *d)
        .map_err(|e| CommandError::Internal(e.to_string()))
}

/// Turns simulation mode on or off for plans built from now on. When the app was started with
/// `--dry-run` it stays on.
#[tauri::command]
#[specta::specta]
pub fn set_dry_run(state: State<'_, AppState>, enabled: bool) -> Result<DryRunState, CommandError> {
    // Saved with the other settings, so the choice survives a restart.
    super::settings::modify(&state, |s| s.dry_run = enabled)?;
    state
        .dry_run
        .lock()
        .map(|d| *d)
        .map_err(|e| CommandError::Internal(e.to_string()))
}

/// Cancels the running cleanup, if any. Items already deleted stay deleted.
#[tauri::command]
#[specta::specta]
pub fn cancel_clean(state: State<'_, AppState>) -> Result<bool, CommandError> {
    let slot = state
        .clean_cancel
        .lock()
        .map_err(|e| CommandError::Internal(e.to_string()))?;
    Ok(slot.as_ref().map(CancelToken::cancel).is_some())
}
