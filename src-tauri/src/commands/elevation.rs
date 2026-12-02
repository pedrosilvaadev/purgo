//! Commands for running as administrator (ADR 0004).

use tauri::{AppHandle, State};

use super::{AppState, CommandError};
use crate::elevation::{self, ElevationError};

/// Whether the app already runs as administrator.
#[tauri::command]
#[specta::specta]
pub fn is_elevated(state: State<'_, AppState>) -> bool {
    state.elevated
}

/// Relaunches LimpaWin as administrator (UAC prompt) and closes this instance. Refused while a
/// cleanup runs. Declining the prompt returns `cancelled` and the app keeps running.
#[tauri::command]
#[specta::specta]
pub fn relaunch_as_admin(app: AppHandle, state: State<'_, AppState>) -> Result<(), CommandError> {
    if state.elevated {
        return Ok(());
    }
    let cleaning = state
        .clean_cancel
        .lock()
        .map(|c| c.is_some())
        .map_err(|e| CommandError::Internal(e.to_string()))?;
    if cleaning {
        return Err(CommandError::Busy("a cleanup is running".into()));
    }
    let forced = state
        .dry_run
        .lock()
        .map(|d| d.forced_by_cli)
        .map_err(|e| CommandError::Internal(e.to_string()))?;

    match elevation::relaunch_as_admin(&elevation::relaunch_args(forced)) {
        Ok(()) => {
            app.exit(0);
            Ok(())
        }
        Err(ElevationError::Declined) => Err(CommandError::Cancelled),
        Err(e) => Err(CommandError::Internal(e.to_string())),
    }
}

/// Quits the app (tray menu "Quit"). Refused while a cleanup runs, like relaunching.
#[tauri::command]
#[specta::specta]
pub fn quit_app(
    app: tauri::AppHandle,
    state: tauri::State<'_, super::AppState>,
) -> Result<(), super::CommandError> {
    let cleaning = state
        .clean_cancel
        .lock()
        .map(|c| c.is_some())
        .unwrap_or(false);
    if cleaning {
        return Err(super::CommandError::Busy("a cleanup is running".into()));
    }
    app.exit(0);
    Ok(())
}
