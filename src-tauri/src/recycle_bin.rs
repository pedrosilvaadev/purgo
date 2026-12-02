//! Read access to the Windows Recycle Bin. Emptying it lives in `cleaner.rs`.

use crate::scanner::categories::RecycleBinProbe;

/// The real Recycle Bin of all drives, queried with `SHQueryRecycleBinW`.
pub struct SystemRecycleBin;

impl RecycleBinProbe for SystemRecycleBin {
    fn size(&self) -> Option<(u64, u64)> {
        query()
    }
}

#[cfg(windows)]
fn query() -> Option<(u64, u64)> {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::{SHQueryRecycleBinW, SHQUERYRBINFO};

    let mut info = SHQUERYRBINFO {
        cbSize: u32::try_from(std::mem::size_of::<SHQUERYRBINFO>()).ok()?,
        ..Default::default()
    };
    // SAFETY: `info` is a valid, initialized SHQUERYRBINFO with cbSize set, and a null root path
    // asks for the total over all drives, as documented for SHQueryRecycleBinW.
    unsafe { SHQueryRecycleBinW(PCWSTR::null(), &mut info) }.ok()?;
    Some((
        u64::try_from(info.i64Size).unwrap_or(0),
        u64::try_from(info.i64NumItems).unwrap_or(0),
    ))
}

#[cfg(not(windows))]
fn query() -> Option<(u64, u64)> {
    None
}

/// Size and item count of the Recycle Bin of all drives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RecycleBinUsage {
    #[specta(type = specta_typescript::Number)]
    pub bytes: u64,
    #[specta(type = specta_typescript::Number)]
    pub items: u64,
}

impl RecycleBinUsage {
    pub fn read(probe: &dyn RecycleBinProbe) -> Option<Self> {
        probe.size().map(|(bytes, items)| Self { bytes, items })
    }
}
