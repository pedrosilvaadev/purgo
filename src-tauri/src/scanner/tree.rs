//! Disk map (channel 8, PLAN.md step 5.4). Read-only.
//!
//! Builds a size tree `depth` levels deep. Below that depth folders are only measured. At every
//! level, children smaller than 0.5% of their parent are merged into one "others" node, so the
//! sunburst stays readable and the payload small. Reparse points are never followed.

use std::fs;
use std::path::{Path, PathBuf};

use rayon::prelude::*;
use serde::Serialize;
use specta::Type;

use super::size::{dir_size, is_reparse_point, SizeOptions};
use super::ScanError;
use crate::cancel::CancelToken;

/// Children below this share of their parent are merged into "others".
pub const OTHERS_SHARE: f64 = 0.005;
/// Largest depth a caller may ask for.
pub const MAX_DEPTH: u32 = 6;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TreeNode {
    /// File or folder name; `None` for the "others" node.
    pub name: Option<String>,
    /// `None` for the "others" node.
    pub path: Option<PathBuf>,
    #[specta(type = specta_typescript::Number)]
    pub bytes: u64,
    pub is_dir: bool,
    /// Items merged into this node when it is the "others" node, otherwise 0.
    pub merged: u32,
    /// Largest first; empty for files, for "others" and below the requested depth.
    pub children: Vec<TreeNode>,
    /// A folder below the requested depth that has content: the UI can open it with a new call.
    pub has_more: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DiskTree {
    pub root: TreeNode,
    /// Entries that could not be read.
    #[specta(type = specta_typescript::Number)]
    pub errors: u64,
}

/// Builds the tree of `root`, `depth` levels deep (1 to [`MAX_DEPTH`]).
pub fn build_tree(root: &Path, depth: u32, cancel: &CancelToken) -> Result<DiskTree, ScanError> {
    let meta = fs::symlink_metadata(root).map_err(|source| ScanError::Io {
        path: root.to_path_buf(),
        source,
    })?;
    if is_reparse_point(&meta) {
        return Err(ScanError::ReparsePoint(root.to_path_buf()));
    }
    let errors = std::sync::atomic::AtomicU64::new(0);
    let node = if meta.is_dir() {
        folder(root, depth.clamp(1, MAX_DEPTH), cancel, &errors)
    } else {
        file_node(root, meta.len())
    };
    if cancel.is_cancelled() {
        return Err(ScanError::Cancelled);
    }
    Ok(DiskTree {
        root: node,
        errors: errors.into_inner(),
    })
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

fn file_node(path: &Path, bytes: u64) -> TreeNode {
    TreeNode {
        name: Some(name_of(path)),
        path: Some(path.to_path_buf()),
        bytes,
        is_dir: false,
        merged: 0,
        children: Vec::new(),
        has_more: false,
    }
}

fn folder(
    dir: &Path,
    depth: u32,
    cancel: &CancelToken,
    errors: &std::sync::atomic::AtomicU64,
) -> TreeNode {
    use std::sync::atomic::Ordering;

    let mut node = TreeNode {
        name: Some(name_of(dir)),
        path: Some(dir.to_path_buf()),
        bytes: 0,
        is_dir: true,
        merged: 0,
        children: Vec::new(),
        has_more: false,
    };
    if cancel.is_cancelled() {
        return node;
    }
    if depth == 0 {
        // Below the requested depth: only the size.
        match dir_size(dir, &SizeOptions::default(), cancel) {
            Ok(size) => {
                node.bytes = size.bytes;
                node.has_more = size.files > 0;
                errors.fetch_add(size.errors, Ordering::Relaxed);
            }
            Err(_) => {
                errors.fetch_add(1, Ordering::Relaxed);
            }
        }
        return node;
    }

    let Ok(entries) = fs::read_dir(dir) else {
        errors.fetch_add(1, Ordering::Relaxed);
        return node;
    };
    let mut files = Vec::new();
    let mut subdirs = Vec::new();
    for entry in entries {
        let Ok(entry) = entry else {
            errors.fetch_add(1, Ordering::Relaxed);
            continue;
        };
        let Ok(meta) = entry.metadata() else {
            errors.fetch_add(1, Ordering::Relaxed);
            continue;
        };
        if is_reparse_point(&meta) {
            continue;
        }
        if meta.is_dir() {
            subdirs.push(entry.path());
        } else {
            files.push(file_node(&entry.path(), meta.len()));
        }
    }
    let mut children: Vec<TreeNode> = subdirs
        .par_iter()
        .map(|sub| folder(sub, depth - 1, cancel, errors))
        .collect();
    children.extend(files);

    node.bytes = children.iter().map(|c| c.bytes).sum();
    node.children = merge_small(children, node.bytes);
    node
}

/// Sorts children by size and merges those below [`OTHERS_SHARE`] of `total` into one node.
/// A single small child is kept as it is: merging it would hide its name for nothing.
fn merge_small(mut children: Vec<TreeNode>, total: u64) -> Vec<TreeNode> {
    children.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
    // Truncation is fine: this is a display threshold.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let threshold = (total as f64 * OTHERS_SHARE) as u64;
    let split = children
        .iter()
        .position(|c| c.bytes < threshold || c.bytes == 0)
        .unwrap_or(children.len());
    if children.len() - split < 2 {
        children.retain(|c| c.bytes > 0);
        return children;
    }
    let small = children.split_off(split);
    let bytes: u64 = small.iter().map(|c| c.bytes).sum();
    if bytes > 0 {
        children.push(TreeNode {
            name: None,
            path: None,
            bytes,
            is_dir: false,
            merged: u32::try_from(small.len()).unwrap_or(u32::MAX),
            children: Vec::new(),
            has_more: false,
        });
    }
    children
}
