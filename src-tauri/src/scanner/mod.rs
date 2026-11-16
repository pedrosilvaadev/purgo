//! Read-only scanning. Nothing in this module deletes files.

pub mod size;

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
    #[error("scan cancelled")]
    Cancelled,
}
