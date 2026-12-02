//! Size and free space of the system drive (header of the main window, PLAN.md section 6).

use serde::Serialize;
use specta::Type;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DiskUsage {
    /// Drive letter with colon, e.g. `C:`.
    pub drive: String,
    #[specta(type = specta_typescript::Number)]
    pub total_bytes: u64,
    #[specta(type = specta_typescript::Number)]
    pub free_bytes: u64,
}

/// The drive Windows is installed on (`%SystemDrive%`, usually `C:`).
pub fn system_drive() -> String {
    std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into())
}

/// Usage of the system drive, or `None` if Windows does not answer.
pub fn system_drive_usage() -> Option<DiskUsage> {
    let drive = system_drive();
    let (total_bytes, free_bytes) = query(&drive)?;
    Some(DiskUsage {
        drive,
        total_bytes,
        free_bytes,
    })
}

#[cfg(windows)]
fn query(drive: &str) -> Option<(u64, u64)> {
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let root: Vec<u16> = format!("{drive}\\")
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let mut free = 0u64;
    let mut total = 0u64;
    // SAFETY: `root` is NUL-terminated and outlives the call; both out pointers are valid.
    unsafe {
        GetDiskFreeSpaceExW(
            PCWSTR(root.as_ptr()),
            Some(&mut free),
            Some(&mut total),
            None,
        )
    }
    .ok()?;
    Some((total, free))
}

#[cfg(not(windows))]
fn query(_drive: &str) -> Option<(u64, u64)> {
    None
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn system_drive_reports_total_and_free_space() {
        let usage = system_drive_usage().unwrap();
        assert!(usage.drive.ends_with(':'));
        assert!(usage.total_bytes > 0);
        assert!(usage.free_bytes <= usage.total_bytes);
    }
}
