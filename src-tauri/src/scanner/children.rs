//! Lists what a Contents-mode category would clean, one line per direct child of its folders
//! (PLAN.md step 8.8). Read-only: nothing here deletes files.
//!
//! Every candidate goes through the same [`Authorizer`] the clean plan uses, and the ones it
//! refuses are dropped, so the UI never offers something the cleanup would not touch. Sizes use
//! the category's own `minAge` and `exclude`, so they match what the plan will report.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use specta::Type;

use super::size::{dir_size, SizeOptions};
use super::ScanError;
use crate::cancel::CancelToken;
use crate::categories::expand::{wildcard_match, EnvVars};
use crate::categories::{Category, CleanMode};
use crate::safety::{Authorizer, DeleteContext};

/// Rows returned at most; the rest is summed into "others".
pub const MAX_CHILDREN: usize = 500;

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ChildEntry {
    /// The path as listed under the category folder. The plan matches exclusions against it.
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    #[specta(type = specta_typescript::Number)]
    pub bytes: u64,
    #[specta(type = specta_typescript::Number)]
    pub files: u64,
    #[specta(type = Option<specta_typescript::Number>)]
    pub modified_ms: Option<u64>,
}

#[derive(Debug, Clone, Default, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CategoryChildren {
    /// Largest first, at most [`MAX_CHILDREN`].
    pub entries: Vec<ChildEntry>,
    /// Items beyond the cap. They stay in the cleanup and cannot be unchecked.
    pub others_count: u32,
    #[specta(type = specta_typescript::Number)]
    pub others_bytes: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum ChildrenError {
    #[error("unknown category {0}")]
    UnknownCategory(String),
    #[error("category {0} cannot be expanded")]
    NotExpandable(String),
    #[error("cancelled")]
    Cancelled,
}

/// Direct children of the folders of `category`, in the same shape `plan_category` cleans them.
pub fn list_category_children(
    category: &Category,
    env: &EnvVars,
    authorizer: &Authorizer,
    cancel: &CancelToken,
) -> Result<CategoryChildren, ChildrenError> {
    if category.mode != CleanMode::Contents {
        return Err(ChildrenError::NotExpandable(category.id.clone()));
    }
    let scope = category.resolve_paths(env);
    let delete_ctx = DeleteContext::Category {
        scope: &scope,
        mode: category.mode,
    };
    let opts = SizeOptions {
        min_age: category.min_age,
        exclude: category.exclude.clone(),
    };

    let mut all = Vec::new();
    for dir in &scope {
        let Ok(read) = fs::read_dir(dir) else {
            continue;
        };
        for entry in read.flatten() {
            if cancel.is_cancelled() {
                return Err(ChildrenError::Cancelled);
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if category.exclude.iter().any(|p| wildcard_match(p, &name)) {
                continue;
            }
            let path = entry.path();
            // Denied (junctions, protected folders, ...) and vanished entries are never shown.
            let Ok(item) = authorizer.authorize(&path, &delete_ctx) else {
                continue;
            };
            let size = match dir_size(item.as_path(), &opts, cancel) {
                Ok(size) => size,
                Err(ScanError::Cancelled) => return Err(ChildrenError::Cancelled),
                Err(_) => continue,
            };
            // Same rule as the plan: all-recent entries would not be cleaned.
            if size.files == 0 && size.skipped_recent > 0 {
                continue;
            }
            let modified_ms = fs::symlink_metadata(item.as_path())
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(millis);
            all.push(ChildEntry {
                path,
                name,
                is_dir: item.is_dir(),
                bytes: size.bytes,
                files: size.files,
                modified_ms,
            });
        }
    }

    all.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
    let rest = all.split_off(all.len().min(MAX_CHILDREN));
    Ok(CategoryChildren {
        entries: all,
        others_count: u32::try_from(rest.len()).unwrap_or(u32::MAX),
        others_bytes: rest.iter().map(|e| e.bytes).sum(),
    })
}

fn millis(time: SystemTime) -> Option<u64> {
    let elapsed = time.duration_since(UNIX_EPOCH).ok()?;
    u64::try_from(elapsed.as_millis()).ok()
}
