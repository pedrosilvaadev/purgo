use serde::Serialize;
use specta::Type;
use tauri::State;

use super::{AppState, CommandError};
use crate::startup::{self, StartupItem, ToggleError, WindowsStartup};

/// Every startup item: Run keys, Startup folders and logon tasks. Read-only.
#[tauri::command]
#[specta::specta]
pub async fn list_startup_items(
    state: State<'_, AppState>,
) -> Result<Vec<StartupItem>, CommandError> {
    let elevated = state.elevated;
    tauri::async_runtime::spawn_blocking(move || startup::list_items(&WindowsStartup, elevated))
        .await
        .map_err(|e| CommandError::Internal(e.to_string()))
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StartupToggle {
    pub items: Vec<StartupItem>,
    /// Simulation mode was on: nothing was written.
    pub simulated: bool,
}

/// Enables or disables a startup item through its `StartupApproved` value (reversible; the entry
/// itself is never changed). In simulation mode nothing is written.
#[tauri::command]
#[specta::specta]
pub async fn set_startup_enabled(
    state: State<'_, AppState>,
    id: String,
    enabled: bool,
) -> Result<StartupToggle, CommandError> {
    let elevated = state.elevated;
    let simulated = state
        .dry_run
        .lock()
        .map(|d| d.enabled)
        .map_err(|e| CommandError::Internal(e.to_string()))?;
    tauri::async_runtime::spawn_blocking(move || {
        startup::set_enabled(&WindowsStartup, elevated, &id, enabled, !simulated).map_err(|e| {
            match e {
                ToggleError::Unknown(_) | ToggleError::ReadOnly(_) => {
                    CommandError::Plan(e.to_string())
                }
                ToggleError::Write(_) => CommandError::Internal(e.to_string()),
            }
        })?;
        Ok(StartupToggle {
            items: startup::list_items(&WindowsStartup, elevated),
            simulated,
        })
    })
    .await
    .map_err(|e| CommandError::Internal(e.to_string()))?
}
