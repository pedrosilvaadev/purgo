//! Thin Tauri command layer: validates input and calls the domain modules.

pub mod scan;

use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;

use crate::cancel::CancelToken;
use crate::categories::Catalog;

/// State shared by all commands.
pub struct AppState {
    pub catalog: Arc<Catalog>,
    pub scan_cancel: Mutex<Option<CancelToken>>,
}

impl AppState {
    pub fn new(catalog: Catalog) -> Self {
        Self {
            catalog: Arc::new(catalog),
            scan_cancel: Mutex::new(None),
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
    #[error("internal: {0}")]
    Internal(String),
}
