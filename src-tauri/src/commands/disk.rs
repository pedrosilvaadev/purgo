use super::CommandError;
use crate::disk::{self, DiskUsage};

/// Total and free space of the system drive, for the header bar.
#[tauri::command]
#[specta::specta]
pub async fn get_disk_usage() -> Result<DiskUsage, CommandError> {
    tauri::async_runtime::spawn_blocking(disk::system_drive_usage)
        .await
        .map_err(|e| CommandError::Internal(e.to_string()))?
        .ok_or_else(|| CommandError::Internal(format!("cannot read {}", disk::system_drive())))
}
