//! Administrator rights for the few catalog categories that need them (PLAN.md step 4.6).
//!
//! LimpaWin runs without elevation. To clean an admin-only category the user relaunches the
//! whole app as administrator (UAC prompt); see ADR 0004. There is no elevated helper process.

use std::ffi::OsString;

/// Why the relaunch did not happen.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ElevationError {
    /// The user said "No" in the UAC prompt.
    #[error("the UAC prompt was declined")]
    Declined,
    #[error("could not relaunch as administrator: {0}")]
    Failed(String),
}

/// Arguments for the elevated instance: only the flags it must keep, never user input.
pub fn relaunch_args(dry_run_forced: bool) -> Vec<OsString> {
    if dry_run_forced {
        vec![OsString::from("--dry-run")]
    } else {
        Vec::new()
    }
}

/// Quotes arguments for `ShellExecuteW`. Only the fixed flags above are passed, so a simple
/// join is enough; anything with a quote or space is rejected rather than escaped.
fn join_args(args: &[OsString]) -> Result<String, ElevationError> {
    let mut parts = Vec::with_capacity(args.len());
    for arg in args {
        let s = arg
            .to_str()
            .filter(|s| !s.is_empty() && !s.contains(['"', ' ', '\t']))
            .ok_or_else(|| ElevationError::Failed(format!("unsupported argument {arg:?}")))?;
        parts.push(s.to_owned());
    }
    Ok(parts.join(" "))
}

/// Whether this process runs elevated (UAC "administrator" token).
#[cfg(windows)]
pub fn is_elevated() -> bool {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{
        GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    let mut token = HANDLE::default();
    // SAFETY: the pseudo handle of the current process is always valid; `token` is a valid out
    // pointer and is closed below.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }.is_err() {
        return false;
    }
    let mut elevation = TOKEN_ELEVATION::default();
    let mut returned = 0u32;
    let size = u32::try_from(std::mem::size_of::<TOKEN_ELEVATION>()).unwrap_or(4);
    // SAFETY: the buffer is a TOKEN_ELEVATION of exactly `size` bytes; `token` is open.
    let ok = unsafe {
        GetTokenInformation(
            token,
            TokenElevation,
            Some(std::ptr::from_mut(&mut elevation).cast()),
            size,
            &mut returned,
        )
    }
    .is_ok();
    // SAFETY: `token` was opened above and is not used afterwards.
    let _ = unsafe { CloseHandle(token) };
    ok && elevation.TokenIsElevated != 0
}

#[cfg(not(windows))]
pub fn is_elevated() -> bool {
    false
}

/// Starts this executable again with the `runas` verb, which shows the UAC prompt. On success
/// the caller must exit, so two instances never clean at the same time.
#[cfg(windows)]
pub fn relaunch_as_admin(args: &[OsString]) -> Result<(), ElevationError> {
    use windows::core::{w, PCWSTR};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    /// `SE_ERR_ACCESSDENIED`: also what ShellExecute returns when UAC is declined.
    const ACCESS_DENIED: isize = 5;

    let exe = std::env::current_exe().map_err(|e| ElevationError::Failed(e.to_string()))?;
    let wide = |s: &std::ffi::OsStr| -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        s.encode_wide().chain(std::iter::once(0)).collect()
    };
    let file = wide(exe.as_os_str());
    let params = wide(OsString::from(join_args(args)?).as_os_str());

    // SAFETY: every string is NUL-terminated and outlives the call.
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("runas"),
            PCWSTR(file.as_ptr()),
            PCWSTR(params.as_ptr()),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    match result.0 as isize {
        code if code > 32 => Ok(()),
        ACCESS_DENIED => Err(ElevationError::Declined),
        code => Err(ElevationError::Failed(format!(
            "ShellExecuteW returned {code}"
        ))),
    }
}

#[cfg(not(windows))]
pub fn relaunch_as_admin(_args: &[OsString]) -> Result<(), ElevationError> {
    Err(ElevationError::Failed("only supported on Windows".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_dry_run_flag_and_nothing_else() {
        assert_eq!(relaunch_args(true), vec![OsString::from("--dry-run")]);
        assert!(relaunch_args(false).is_empty());
        assert_eq!(join_args(&relaunch_args(true)), Ok("--dry-run".into()));
        assert_eq!(join_args(&[]), Ok(String::new()));
    }

    #[test]
    fn refuses_arguments_that_would_need_quoting() {
        for bad in ["a b", "\"x", "", "x\ty"] {
            assert!(join_args(&[OsString::from(bad)]).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn elevation_check_does_not_fail() {
        // The test runner is usually not elevated; the call must simply answer.
        let _ = is_elevated();
    }
}
