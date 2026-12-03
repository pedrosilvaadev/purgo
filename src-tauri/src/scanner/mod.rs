//! Read-only scanning. Nothing in this module deletes files.

pub mod categories;
pub mod children;
pub mod duplicates;
pub mod large_files;
pub mod node_modules;
pub mod size;
pub mod tree;

use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum ScanError {
    #[error("cannot read {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("{0} is a junction, symbolic link or other reparse point and is not followed")]
    ReparsePoint(PathBuf),
    #[error("environment: {0}")]
    Environment(String),
    #[error("scan cancelled")]
    Cancelled,
}
