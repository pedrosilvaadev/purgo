//! One-time move of the data folders from the app's former name (PLAN.md step 8.4).
//!
//! Settings and history used to live in `%APPDATA%\LimpaWin` and `%LOCALAPPDATA%\LimpaWin`. They
//! now live in a `Purgo` folder next to it. The old folder is renamed, never deleted, and only
//! when the new one does not exist yet.

use std::path::Path;

use crate::categories::expand::EnvVars;

/// Folder name used before the rename.
pub const LEGACY_FOLDER: &str = "LimpaWin";
/// Current folder name.
pub const CURRENT_FOLDER: &str = "Purgo";

/// Renames `<base>\LimpaWin` to `<base>\Purgo` when only the old one exists. Returns whether a
/// rename happened. Errors are logged to stderr and otherwise ignored.
pub fn migrate_data_folder(base: &Path) -> bool {
    let old = base.join(LEGACY_FOLDER);
    let new = base.join(CURRENT_FOLDER);
    if !old.is_dir() || new.exists() {
        return false;
    }
    match std::fs::rename(&old, &new) {
        Ok(()) => true,
        Err(err) => {
            eprintln!(
                "could not move {} to {}: {err}",
                old.display(),
                new.display()
            );
            false
        }
    }
}

/// Runs the migration for both the roaming and the local application data folders.
pub fn migrate_data_folders(env: &EnvVars) {
    migrate_data_folder(&env.app_data);
    migrate_data_folder(&env.local_app_data);
}
