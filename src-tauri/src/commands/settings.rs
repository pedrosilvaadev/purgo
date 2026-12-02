use tauri::State;

use super::{AppState, CommandError};
use crate::settings::Settings;

/// The current settings.
#[tauri::command]
#[specta::specta]
pub fn get_settings(state: State<'_, AppState>) -> Result<Settings, CommandError> {
    state
        .settings
        .lock()
        .map(|s| s.clone())
        .map_err(|e| CommandError::Internal(e.to_string()))
}

/// Replaces every setting (after checking the values), applies them and saves them.
#[tauri::command]
#[specta::specta]
pub fn update_settings(
    state: State<'_, AppState>,
    settings: Settings,
) -> Result<Settings, CommandError> {
    apply(&state, settings.sanitize())
}

/// Puts every setting back to its default and saves.
#[tauri::command]
#[specta::specta]
pub fn reset_settings(state: State<'_, AppState>) -> Result<Settings, CommandError> {
    apply(&state, Settings::default())
}

/// Changes the settings with `change`, then applies and saves them.
pub fn modify(
    state: &AppState,
    change: impl FnOnce(&mut Settings),
) -> Result<Settings, CommandError> {
    let mut settings = get_current(state)?;
    change(&mut settings);
    apply(state, settings.sanitize())
}

fn get_current(state: &AppState) -> Result<Settings, CommandError> {
    state
        .settings
        .lock()
        .map(|s| s.clone())
        .map_err(|e| CommandError::Internal(e.to_string()))
}

/// Stores the settings in memory, pushes the ones the backend uses (simulation mode, detailed
/// log) to their live state, and writes the file.
fn apply(state: &AppState, settings: Settings) -> Result<Settings, CommandError> {
    let internal = |e: &dyn std::fmt::Display| CommandError::Internal(e.to_string());
    {
        let mut dry_run = state.dry_run.lock().map_err(|e| internal(&e))?;
        *dry_run = dry_run.with_enabled(settings.dry_run);
    }
    *state.verbose_log.lock().map_err(|e| internal(&e))? = settings.verbose_log;
    *state.settings.lock().map_err(|e| internal(&e))? = settings.clone();
    if let Some(store) = &state.settings_store {
        store.save(&settings).map_err(|e| internal(&e))?;
    }
    Ok(settings)
}
