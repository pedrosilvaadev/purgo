use super::CommandError;
use crate::disk::{self, DiskUsage};
use crate::recycle_bin::{RecycleBinUsage, SystemRecycleBin};

/// Total and free space of the system drive, for the header bar.
#[tauri::command]
#[specta::specta]
pub async fn get_disk_usage() -> Result<DiskUsage, CommandError> {
    tauri::async_runtime::spawn_blocking(disk::system_drive_usage)
        .await
        .map_err(|e| CommandError::Internal(e.to_string()))?
        .ok_or_else(|| CommandError::Internal(format!("cannot read {}", disk::system_drive())))
}

/// Size and item count of the Recycle Bin. Read-only: emptying goes through the clean plan.
#[tauri::command]
#[specta::specta]
pub async fn get_recycle_bin() -> Result<RecycleBinUsage, CommandError> {
    tauri::async_runtime::spawn_blocking(|| RecycleBinUsage::read(&SystemRecycleBin))
        .await
        .map_err(|e| CommandError::Internal(e.to_string()))?
        .ok_or_else(|| CommandError::Internal("cannot query the Recycle Bin".into()))
}
