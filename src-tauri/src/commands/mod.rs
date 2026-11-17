//! Thin Tauri command layer: validates input and calls the domain modules.

pub mod clean;
pub mod scan;

use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;

use crate::cancel::CancelToken;
use crate::categories::expand::EnvVars;
use crate::categories::Catalog;
use crate::plan::PlanStore;
use crate::safety::{Authorizer, SafetyRoots};

/// State shared by all commands.
pub struct AppState {
    pub catalog: Arc<Catalog>,
    pub scan_cancel: Mutex<Option<CancelToken>>,
    pub clean_cancel: Mutex<Option<CancelToken>>,
    /// `None` when the profile variables are missing: cleaning is then unavailable.
    pub env: Option<EnvVars>,
    pub authorizer: Option<Arc<Authorizer>>,
    pub plans: PlanStore,
    pub dry_run: Mutex<bool>,
}

impl AppState {
    pub fn new(catalog: Catalog, dry_run: bool) -> Self {
        Self {
            catalog: Arc::new(catalog),
            scan_cancel: Mutex::new(None),
            clean_cancel: Mutex::new(None),
            env: EnvVars::from_process(),
            authorizer: SafetyRoots::for_current_user().map(|r| Arc::new(Authorizer::new(r))),
            plans: PlanStore::default(),
            dry_run: Mutex::new(dry_run),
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
    #[error("plan: {0}")]
    Plan(String),
    #[error("internal: {0}")]
    Internal(String),
}
