use tauri::State;

use super::{AppState, CommandError};
use crate::history::HistoryEntry;

/// The most recent cleanups, newest first.
#[tauri::command]
#[specta::specta]
pub async fn get_history(
    state: State<'_, AppState>,
    limit: u32,
) -> Result<Vec<HistoryEntry>, CommandError> {
    let Some(history) = state.history.clone() else {
        return Ok(Vec::new());
    };
    let limit = usize::try_from(limit).unwrap_or(usize::MAX);
    tauri::async_runtime::spawn_blocking(move || history.recent(limit))
        .await
        .map_err(|e| CommandError::Internal(e.to_string()))?
        .map_err(|e| CommandError::Internal(e.to_string()))
}
