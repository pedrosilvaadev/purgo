use tauri::State;

use super::{AppState, CommandError};
use crate::cancel::CancelToken;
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
    let dry_run = state.dry_run.lock().map(|d| *d).unwrap_or(true);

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
        other => CommandError::Plan(other.to_string()),
    }
}
