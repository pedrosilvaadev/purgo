//! Thin Tauri command layer: validates input and calls the domain modules.

pub mod clean;
pub mod disk;
pub mod elevation;
pub mod history;
pub mod scan;
pub mod settings;
pub mod startup;

use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;

use crate::cancel::CancelToken;
use crate::categories::expand::EnvVars;
use crate::categories::Catalog;
use crate::history::History;
use crate::plan::PlanStore;
use crate::safety::{Authorizer, SafetyRoots};

/// State shared by all commands.
pub struct AppState {
    pub catalog: Arc<Catalog>,
    pub scan_cancel: Mutex<Option<CancelToken>>,
    pub clean_cancel: Mutex<Option<CancelToken>>,
    /// Token shared by the category listings in flight. Replaced when cancelled.
    pub children_cancel: Mutex<CancelToken>,
    /// `None` when the profile variables are missing: cleaning is then unavailable.
    pub env: Option<EnvVars>,
    pub authorizer: Option<Arc<Authorizer>>,
    pub plans: PlanStore,
    pub dry_run: Mutex<DryRunState>,
    /// Write individual paths to the history (detailed log, off by default).
    pub verbose_log: Mutex<bool>,
    pub settings: Mutex<crate::settings::Settings>,
    /// `None` when `%APPDATA%` is unknown: settings then last until the app closes.
    pub settings_store: Option<crate::settings::SettingsStore>,
    /// `None` when `%LOCALAPPDATA%` is unknown: cleanups still run but are not recorded.
    pub history: Option<History>,
    /// Running as administrator (checked once at startup).
    pub elevated: bool,
}

impl AppState {
    pub fn new(catalog: Catalog, dry_run: DryRunState) -> Self {
        let env = EnvVars::from_process();
        let history = env
            .as_ref()
            .map(|e| History::for_local_app_data(&e.local_app_data));
        let settings_store = env
            .as_ref()
            .map(|e| crate::settings::SettingsStore::for_app_data(&e.app_data));
        let settings = settings_store
            .as_ref()
            .map(crate::settings::SettingsStore::load)
            .unwrap_or_default();
        // The saved simulation mode applies unless `--dry-run` already forced it on.
        let dry_run = dry_run.with_enabled(settings.dry_run);
        Self {
            catalog: Arc::new(catalog),
            scan_cancel: Mutex::new(None),
            clean_cancel: Mutex::new(None),
            children_cancel: Mutex::new(CancelToken::new()),
            env,
            authorizer: SafetyRoots::for_current_user().map(|r| Arc::new(Authorizer::new(r))),
            plans: PlanStore::default(),
            dry_run: Mutex::new(dry_run),
            verbose_log: Mutex::new(settings.verbose_log),
            settings: Mutex::new(settings),
            settings_store,
            history,
            elevated: crate::elevation::is_elevated(),
        }
    }
}

/// Simulation mode (PLAN.md section 4, rule 10): plans built while it is on delete nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DryRunState {
    pub enabled: bool,
    /// Started with `--dry-run`: the mode stays on until the app is restarted without it.
    pub forced_by_cli: bool,
}

impl DryRunState {
    /// State for an app started with `--dry-run`.
    pub fn forced() -> Self {
        Self {
            enabled: true,
            forced_by_cli: true,
        }
    }

    /// Applies the Settings toggle. The command-line flag cannot be turned off from the UI.
    pub fn with_enabled(self, enabled: bool) -> Self {
        Self {
            enabled: enabled || self.forced_by_cli,
            ..self
        }
    }
}

/// Error returned to the frontend. The message is for logs; the UI shows a translated text
/// chosen from `kind`.
#[derive(Debug, Clone, Serialize, Type, thiserror::Error)]
#[serde(tag = "kind", content = "message", rename_all = "camelCase")]
pub enum CommandError {
    #[error("cancelled")]
    Cancelled,
    #[error("busy: {0}")]
    Busy(String),
    #[error("environment: {0}")]
    Environment(String),
    #[error("exclusion mismatch")]
    ExclusionMismatch,
    #[error("plan: {0}")]
    Plan(String),
    #[error("internal: {0}")]
    Internal(String),
}

#[cfg(test)]
mod tests {
    use super::DryRunState;

    #[test]
    fn settings_toggle_switches_dry_run() {
        let state = DryRunState::default().with_enabled(true);
        assert!(state.enabled);
        assert!(!state.with_enabled(false).enabled);
    }

    #[test]
    fn command_line_flag_cannot_be_turned_off() {
        let state = DryRunState::forced().with_enabled(false);
        assert!(state.enabled);
        assert!(state.forced_by_cli);
    }
}
