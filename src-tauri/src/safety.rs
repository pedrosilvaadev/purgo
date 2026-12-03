//! The only door to deletion (PLAN.md section 4).
//!
//! [`Authorizer::authorize`] checks a path against every safety rule and returns an
//! [`AuthorizedPath`], a newtype that cannot be built anywhere else. The deletion primitives in
//! this module accept nothing but an `AuthorizedPath`, and CI fails if any other file than this
//! one and `cleaner.rs` mentions a deletion API. See ADR 0003 for the design decisions.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf, Prefix};

use serde::Serialize;
use specta::Type;

use crate::categories::expand::{wildcard_match, EnvVars};
use crate::categories::CleanMode;
use crate::scanner::size::is_reparse_point;

/// Why a deletion was requested. Each context has its own rules.
#[derive(Debug, Clone, Copy)]
pub enum DeleteContext<'a> {
    /// Cleaning a catalog category. `scope` holds the category's resolved catalog paths:
    /// with [`CleanMode::Contents`] the target must be strictly inside one of them, with
    /// [`CleanMode::Files`] it must be one of them.
    Category {
        scope: &'a [PathBuf],
        mode: CleanMode,
    },
    /// A single file picked on the Large files screen.
    LargeFile,
    /// A single file picked on the Duplicates screen.
    Duplicate,
    /// A folder named exactly `node_modules`.
    NodeModules,
}

impl DeleteContext<'_> {
    /// Contexts allowed to reach user content folders (Documents, Desktop...).
    fn reaches_user_content(&self) -> bool {
        !matches!(self, Self::Category { .. })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type, thiserror::Error)]
#[serde(tag = "reason", content = "detail", rename_all = "camelCase")]
pub enum Denied {
    #[error("path does not exist")]
    NotFound,
    #[error("path must be absolute, on a drive letter, without '.' or '..'")]
    NotAbsoluteOrRelativeParts,
    #[error("UNC and device paths are not allowed")]
    Unc,
    #[error("network drives are not allowed")]
    NetworkDrive,
    #[error("read-only volumes are not allowed")]
    ReadOnlyVolume,
    #[error("{0} is a junction, symbolic link or other reparse point")]
    ReparsePoint(String),
    #[error("outside the folders Purgo may clean")]
    OutsideAllowedRoots,
    #[error("an allowed root itself is never deleted, only its contents")]
    IsAllowedRoot,
    #[error("contains a protected folder: {0}")]
    ContainsProtected(String),
    #[error("protected folder: {0}")]
    Protected(String),
    #[error("belongs to another user")]
    OtherUser,
    #[error("Purgo's own folder")]
    OwnAppFolder,
    #[error("browser profile data outside the catalog cache folders")]
    BrowserProfile,
    #[error("the Recycle Bin is only emptied through the Windows API")]
    RecycleBinFolder,
    #[error("outside the category's catalog paths")]
    OutsideCategory,
    #[error("wrong kind of item for this action: {0}")]
    WrongKind(String),
    #[error("cannot inspect path: {0}")]
    Io(String),
}

/// A path that passed [`Authorizer::authorize`]. It has no public constructor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorizedPath {
    path: PathBuf,
    is_dir: bool,
}

impl AuthorizedPath {
    pub fn as_path(&self) -> &Path {
        &self.path
    }

    pub fn is_dir(&self) -> bool {
        self.is_dir
    }
}

/// The folders the rules are built from, canonicalized once.
#[derive(Debug, Clone)]
pub struct SafetyRoots {
    pub user_profile: PathBuf,
    /// Allowed roots: the profile, AppData folders, TEMP, Windows\Temp and the Windows Update
    /// download cache.
    pub allowed: Vec<PathBuf>,
    /// Folder that holds every user profile (`C:\Users`).
    pub users_dir: Option<PathBuf>,
    /// Documents, Desktop, Pictures, Videos, Music and OneDrive folders.
    pub user_content: Vec<PathBuf>,
    /// Credentials and keys. Never deletable, in any context.
    pub secrets: Vec<PathBuf>,
    /// Browser user-data folders. Only catalog cache folders inside them may be deleted.
    pub browser_profiles: Vec<PathBuf>,
    /// Purgo's own data and install folders.
    pub own_app: Vec<PathBuf>,
}

const USER_CONTENT: &[&str] = &["Documents", "Desktop", "Pictures", "Videos", "Music"];
const SECRET_DIRS: &[&str] = &[
    ".ssh",
    ".gnupg",
    ".aws",
    ".azure",
    ".kube",
    r"AppData\Roaming\Microsoft\Credentials",
    r"AppData\Local\Microsoft\Credentials",
    r"AppData\Roaming\Microsoft\Protect",
];
const BROWSER_DIRS_LOCAL: &[&str] = &[
    r"Google\Chrome\User Data",
    r"Microsoft\Edge\User Data",
    r"BraveSoftware\Brave-Browser\User Data",
    r"Mozilla\Firefox\Profiles",
];

impl SafetyRoots {
    /// Rules for a given set of profile folders. Does not consult Windows known folders, so
    /// tests can run against a fake profile.
    pub fn from_env(env: &EnvVars) -> Self {
        let canon = |p: &Path| dunce::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        let profile = canon(&env.user_profile);
        let local = canon(&env.local_app_data);
        let roaming = canon(&env.app_data);

        let mut user_content: Vec<PathBuf> = USER_CONTENT.iter().map(|d| profile.join(d)).collect();
        if let Ok(entries) = fs::read_dir(&profile) {
            for entry in entries.flatten() {
                if wildcard_match("OneDrive*", &entry.file_name().to_string_lossy()) {
                    user_content.push(entry.path());
                }
            }
        }

        let mut browser_profiles: Vec<PathBuf> =
            BROWSER_DIRS_LOCAL.iter().map(|d| local.join(d)).collect();
        browser_profiles.push(roaming.join(r"Mozilla\Firefox\Profiles"));

        Self {
            allowed: vec![
                profile.clone(),
                local.clone(),
                roaming.clone(),
                canon(&env.temp),
                canon(&env.windir.join("Temp")),
                canon(&env.windir.join(r"SoftwareDistribution\Download")),
            ],
            users_dir: profile.parent().map(Path::to_path_buf),
            user_content,
            secrets: SECRET_DIRS.iter().map(|d| profile.join(d)).collect(),
            browser_profiles,
            own_app: vec![
                local.join("Purgo"),
                roaming.join("Purgo"),
                // Former name: kept protected until the data folders are migrated.
                local.join("LimpaWin"),
                roaming.join("LimpaWin"),
            ],
            user_profile: profile,
        }
    }

    /// Rules for the current user, including redirected known folders (a Documents folder moved
    /// to another drive is still protected) and the folder Purgo runs from.
    pub fn for_current_user() -> Option<Self> {
        let mut roots = Self::from_env(&EnvVars::from_process()?);
        roots.user_content.extend(known_folders());
        if let Some(dir) = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf))
        {
            roots.own_app.push(dir);
        }
        Some(roots)
    }
}

pub struct Authorizer {
    roots: SafetyRoots,
}

impl Authorizer {
    pub fn new(roots: SafetyRoots) -> Self {
        Self { roots }
    }

    pub fn roots(&self) -> &SafetyRoots {
        &self.roots
    }

    /// Checks `path` against every rule in PLAN.md section 4 for the given context.
    pub fn authorize(&self, path: &Path, ctx: &DeleteContext) -> Result<AuthorizedPath, Denied> {
        // 1. Shape of the path, before touching the file system (a UNC path would reach out to
        //    the network as soon as we stat it).
        check_shape(path)?;
        check_volume(path)?;

        // 2. No reparse point anywhere along the path, then canonicalize.
        check_no_reparse_points(path)?;
        let canonical = dunce::canonicalize(path).map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => Denied::NotFound,
            _ => Denied::Io(e.to_string()),
        })?;
        check_no_reparse_points(&canonical)?;
        let meta = fs::symlink_metadata(&canonical).map_err(|e| Denied::Io(e.to_string()))?;
        let is_dir = meta.is_dir();

        // 3. What kind of item each context may delete.
        match ctx {
            DeleteContext::LargeFile | DeleteContext::Duplicate if !meta.is_file() => {
                return Err(Denied::WrongKind("expected a file".into()));
            }
            DeleteContext::NodeModules => {
                let named = canonical.file_name().is_some_and(|n| n == "node_modules");
                if !is_dir || !named {
                    return Err(Denied::WrongKind(
                        "expected a folder named node_modules".into(),
                    ));
                }
            }
            _ => {}
        }

        let roots = &self.roots;
        if is_recycle_bin(&canonical) {
            return Err(Denied::RecycleBinFolder);
        }
        if roots.own_app.iter().any(|d| is_within(&canonical, d)) {
            return Err(Denied::OwnAppFolder);
        }
        if let Some(users) = &roots.users_dir {
            if is_inside(&canonical, users) && !is_within(&canonical, &roots.user_profile) {
                return Err(Denied::OtherUser);
            }
        }

        // 4. Inside an allowed root, never a root itself.
        if roots.allowed.iter().any(|r| same_path(&canonical, r)) {
            return Err(Denied::IsAllowedRoot);
        }
        if !roots.allowed.iter().any(|r| is_inside(&canonical, r)) {
            return Err(Denied::OutsideAllowedRoots);
        }

        // 5. Never delete a folder that contains something protected.
        let guarded = roots
            .allowed
            .iter()
            .chain(&roots.user_content)
            .chain(&roots.secrets)
            .chain(&roots.browser_profiles)
            .chain(&roots.own_app);
        if let Some(inner) = guarded.into_iter().find(|g| is_inside(g, &canonical)) {
            return Err(Denied::ContainsProtected(inner.display().to_string()));
        }

        // 6. Protected folders.
        if let Some(secret) = roots.secrets.iter().find(|s| is_within(&canonical, s)) {
            return Err(Denied::Protected(secret.display().to_string()));
        }
        let in_browser = roots
            .browser_profiles
            .iter()
            .any(|b| is_within(&canonical, b));
        if in_browser && !matches!(ctx, DeleteContext::Category { .. }) {
            return Err(Denied::BrowserProfile);
        }
        if !ctx.reaches_user_content() {
            if let Some(dir) = roots.user_content.iter().find(|u| is_within(&canonical, u)) {
                return Err(Denied::Protected(dir.display().to_string()));
            }
        }

        // 7. Category cleanups stay inside their own catalog paths.
        if let DeleteContext::Category { scope, mode } = ctx {
            let scope: Vec<PathBuf> = scope
                .iter()
                .filter_map(|p| dunce::canonicalize(p).ok())
                .collect();
            let ok = match mode {
                CleanMode::Contents => scope.iter().any(|s| is_inside(&canonical, s)),
                CleanMode::Files => {
                    meta.is_file() && scope.iter().any(|s| same_path(&canonical, s))
                }
                CleanMode::RecycleBin | CleanMode::Command => false,
            };
            if !ok {
                return Err(if in_browser {
                    Denied::BrowserProfile
                } else {
                    Denied::OutsideCategory
                });
            }
        }

        Ok(AuthorizedPath {
            path: canonical,
            is_dir,
        })
    }
}

// ---------------------------------------------------------------------------------------------
// Deletion primitives. They only take an AuthorizedPath.

/// Deletes the file, or the folder and everything in it. Junctions inside a folder are removed
/// as links: `remove_dir_all` never follows them.
pub fn delete_permanently(item: &AuthorizedPath) -> io::Result<()> {
    recheck(item)?;
    if item.is_dir {
        fs::remove_dir_all(&item.path)
    } else {
        fs::remove_file(&item.path)
    }
}

/// Deletes a folder only if it is empty (used after age-filtered cleanups).
pub fn delete_empty_dir(item: &AuthorizedPath) -> io::Result<()> {
    recheck(item)?;
    fs::remove_dir(&item.path)
}

/// Sends the file or folder to the Recycle Bin.
pub fn move_to_recycle_bin(item: &AuthorizedPath) -> io::Result<()> {
    recheck(item)?;
    trash::delete(&item.path).map_err(|e| io::Error::other(e.to_string()))
}

/// Result of [`delete_tree`].
#[derive(Debug, Default)]
pub struct TreeOutcome {
    pub freed_bytes: u64,
    pub deleted_files: u64,
    /// Files kept because the `keep` filter asked for it (too recent, excluded...).
    pub kept: u64,
    /// Entries that could not be deleted (locked, access denied...).
    pub failures: Vec<(PathBuf, io::Error)>,
}

impl TreeOutcome {
    fn merge(mut self, other: Self) -> Self {
        self.freed_bytes += other.freed_bytes;
        self.deleted_files += other.deleted_files;
        self.kept += other.kept;
        self.failures.extend(other.failures);
        self
    }
}

/// Deletes an authorized file or folder entry by entry, so one locked file does not stop the
/// rest and the freed size is exact.
///
/// - Reparse points inside the folder are removed as links and never followed.
/// - Files for which `keep(path, metadata)` returns true are left in place, and so are the
///   folders that still contain them. The authorized folder itself is never removed when
///   `remove_root` is false (the "contents" mode of the catalog).
/// - Stops early when `cancel` is set.
/// - `progress(bytes, files)` is called after each file that was really removed (possibly from
///   several threads at once); kept and failed files are never reported.
pub fn delete_tree(
    item: &AuthorizedPath,
    remove_root: bool,
    keep: &(dyn Fn(&Path, &fs::Metadata) -> bool + Sync),
    cancel: &crate::cancel::CancelToken,
    progress: &(dyn Fn(u64, u64) + Sync),
) -> TreeOutcome {
    let mut outcome = TreeOutcome::default();
    if let Err(err) = recheck(item) {
        outcome.failures.push((item.path.clone(), err));
        return outcome;
    }
    if !item.is_dir {
        return match fs::symlink_metadata(&item.path) {
            Ok(meta) if keep(&item.path, &meta) => TreeOutcome {
                kept: 1,
                ..TreeOutcome::default()
            },
            Ok(meta) => delete_one_file(&item.path, &meta, progress),
            Err(err) => TreeOutcome {
                failures: vec![(item.path.clone(), err)],
                ..TreeOutcome::default()
            },
        };
    }
    let outcome = delete_dir_contents(&item.path, keep, cancel, progress);
    if remove_root && outcome.failures.is_empty() && outcome.kept == 0 && !cancel.is_cancelled() {
        let mut outcome = outcome;
        if let Err(err) = fs::remove_dir(&item.path) {
            outcome.failures.push((item.path.clone(), err));
        }
        return outcome;
    }
    outcome
}

fn delete_dir_contents(
    dir: &Path,
    keep: &(dyn Fn(&Path, &fs::Metadata) -> bool + Sync),
    cancel: &crate::cancel::CancelToken,
    progress: &(dyn Fn(u64, u64) + Sync),
) -> TreeOutcome {
    use rayon::prelude::*;

    let mut outcome = TreeOutcome::default();
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(err) => {
            outcome.failures.push((dir.to_path_buf(), err));
            return outcome;
        }
    };

    let mut subdirs = Vec::new();
    for entry in entries {
        if cancel.is_cancelled() {
            return outcome;
        }
        let entry = match entry {
            Ok(entry) => entry,
            Err(err) => {
                outcome.failures.push((dir.to_path_buf(), err));
                continue;
            }
        };
        let path = entry.path();
        let meta = match entry.metadata() {
            Ok(meta) => meta,
            Err(err) => {
                outcome.failures.push((path, err));
                continue;
            }
        };
        if keep(&path, &meta) {
            outcome.kept += 1;
        } else if is_reparse_point(&meta) {
            // Remove the link itself. A directory junction or symlink is removed with
            // remove_dir, which never touches the target.
            let removed = if is_directory_link(&meta) {
                fs::remove_dir(&path)
            } else {
                fs::remove_file(&path)
            };
            if let Err(err) = removed {
                outcome.failures.push((path, err));
            }
        } else if meta.is_dir() {
            subdirs.push(path);
        } else {
            outcome = outcome.merge(delete_one_file(&path, &meta, progress));
        }
    }

    let nested = subdirs
        .par_iter()
        .map(|sub| {
            let mut inner = delete_dir_contents(sub, keep, cancel, progress);
            if inner.failures.is_empty() && inner.kept == 0 && !cancel.is_cancelled() {
                if let Err(err) = fs::remove_dir(sub) {
                    inner.failures.push((sub.clone(), err));
                }
            }
            inner
        })
        .reduce(TreeOutcome::default, TreeOutcome::merge);
    outcome.merge(nested)
}

fn delete_one_file(
    path: &Path,
    meta: &fs::Metadata,
    progress: &(dyn Fn(u64, u64) + Sync),
) -> TreeOutcome {
    let mut result = fs::remove_file(path);
    if let Err(err) = &result {
        // Read-only files cannot be deleted on Windows: clear the flag once and retry.
        if err.kind() == io::ErrorKind::PermissionDenied && meta.permissions().readonly() {
            let mut perms = meta.permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            perms.set_readonly(false);
            if fs::set_permissions(path, perms).is_ok() {
                result = fs::remove_file(path);
            }
        }
    }
    match result {
        Ok(()) => {
            progress(meta.len(), 1);
            TreeOutcome {
                freed_bytes: meta.len(),
                deleted_files: 1,
                ..TreeOutcome::default()
            }
        }
        Err(err) => TreeOutcome {
            failures: vec![(path.to_path_buf(), err)],
            ..TreeOutcome::default()
        },
    }
}

/// Junctions and directory symlinks carry FILE_ATTRIBUTE_DIRECTORY, but std reports them as
/// symlinks rather than directories. They must be removed with `remove_dir`.
#[cfg(windows)]
fn is_directory_link(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
    meta.file_attributes() & FILE_ATTRIBUTE_DIRECTORY != 0
}

#[cfg(not(windows))]
fn is_directory_link(meta: &fs::Metadata) -> bool {
    meta.is_dir()
}

/// The item may have been swapped for a reparse point since it was authorized.
fn recheck(item: &AuthorizedPath) -> io::Result<()> {
    let meta = fs::symlink_metadata(&item.path)?;
    if is_reparse_point(&meta) {
        return Err(io::Error::other(
            "became a reparse point after authorization",
        ));
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Rule helpers.

fn check_shape(path: &Path) -> Result<(), Denied> {
    let mut components = path.components();
    match components.next() {
        Some(Component::Prefix(prefix)) => match prefix.kind() {
            Prefix::Disk(_) | Prefix::VerbatimDisk(_) => {}
            _ => return Err(Denied::Unc),
        },
        _ => return Err(Denied::NotAbsoluteOrRelativeParts),
    }
    if components.next() != Some(Component::RootDir) {
        return Err(Denied::NotAbsoluteOrRelativeParts);
    }
    if components.any(|c| matches!(c, Component::CurDir | Component::ParentDir)) {
        return Err(Denied::NotAbsoluteOrRelativeParts);
    }
    Ok(())
}

fn check_no_reparse_points(path: &Path) -> Result<(), Denied> {
    // Check the path and every ancestor below the drive root.
    for ancestor in path.ancestors() {
        if ancestor.parent().is_none() {
            break;
        }
        match fs::symlink_metadata(ancestor) {
            Ok(meta) if is_reparse_point(&meta) => {
                return Err(Denied::ReparsePoint(ancestor.display().to_string()));
            }
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(Denied::NotFound),
            Err(e) => return Err(Denied::Io(e.to_string())),
        }
    }
    Ok(())
}

fn is_recycle_bin(path: &Path) -> bool {
    path.components().any(|c| {
        matches!(c, Component::Normal(name) if name.to_string_lossy().eq_ignore_ascii_case("$Recycle.Bin"))
    })
}

fn lower_components(path: &Path) -> Vec<String> {
    path.components()
        .map(|c| c.as_os_str().to_string_lossy().to_lowercase())
        .collect()
}

/// `path` is `base` or below it (case-insensitive, by whole components).
fn is_within(path: &Path, base: &Path) -> bool {
    let (p, b) = (lower_components(path), lower_components(base));
    p.len() >= b.len() && p[..b.len()] == b[..]
}

/// `path` is strictly below `base`.
fn is_inside(path: &Path, base: &Path) -> bool {
    let (p, b) = (lower_components(path), lower_components(base));
    p.len() > b.len() && p[..b.len()] == b[..]
}

fn same_path(a: &Path, b: &Path) -> bool {
    lower_components(a) == lower_components(b)
}

#[cfg(windows)]
fn check_volume(path: &Path) -> Result<(), Denied> {
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetVolumeInformationW};

    const DRIVE_REMOTE: u32 = 4;
    const FILE_READ_ONLY_VOLUME: u32 = 0x0008_0000;

    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return Err(Denied::NotAbsoluteOrRelativeParts);
    };
    let letter = match prefix.kind() {
        Prefix::Disk(l) | Prefix::VerbatimDisk(l) => char::from(l),
        _ => return Err(Denied::Unc),
    };
    let root: Vec<u16> = format!("{letter}:\\")
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: `root` is a valid NUL-terminated UTF-16 string that outlives both calls.
    let drive_type = unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) };
    if drive_type == DRIVE_REMOTE {
        return Err(Denied::NetworkDrive);
    }
    let mut flags = 0u32;
    // SAFETY: as above; `flags` is a valid out pointer and the other buffers are not requested.
    let queried = unsafe {
        GetVolumeInformationW(
            PCWSTR(root.as_ptr()),
            None,
            None,
            None,
            Some(&mut flags),
            None,
        )
    };
    if queried.is_ok() && flags & FILE_READ_ONLY_VOLUME != 0 {
        return Err(Denied::ReadOnlyVolume);
    }
    Ok(())
}

#[cfg(not(windows))]
fn check_volume(_path: &Path) -> Result<(), Denied> {
    Ok(())
}

/// Windows known folders, including their redirected location (e.g. OneDrive).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KnownFolder {
    Documents,
    Desktop,
    Downloads,
    Pictures,
    Videos,
    Music,
}

fn known_folders() -> Vec<PathBuf> {
    [
        KnownFolder::Documents,
        KnownFolder::Desktop,
        KnownFolder::Pictures,
        KnownFolder::Videos,
        KnownFolder::Music,
    ]
    .into_iter()
    .filter_map(known_folder_path)
    .collect()
}

/// Current path of a known folder, canonicalized, or `None` if Windows does not answer.
#[cfg(windows)]
pub fn known_folder_path(folder: KnownFolder) -> Option<PathBuf> {
    use windows::core::GUID;
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{
        FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music,
        FOLDERID_Pictures, FOLDERID_Videos, SHGetKnownFolderPath, KNOWN_FOLDER_FLAG,
    };

    let id: &GUID = match folder {
        KnownFolder::Documents => &FOLDERID_Documents,
        KnownFolder::Desktop => &FOLDERID_Desktop,
        KnownFolder::Downloads => &FOLDERID_Downloads,
        KnownFolder::Pictures => &FOLDERID_Pictures,
        KnownFolder::Videos => &FOLDERID_Videos,
        KnownFolder::Music => &FOLDERID_Music,
    };
    // SAFETY: `id` points to a valid KNOWNFOLDERID; on success the returned buffer is a
    // NUL-terminated string that we copy and then free with CoTaskMemFree.
    let path = unsafe {
        let raw = SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), None).ok()?;
        let path = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0 as *const _));
        path.map(PathBuf::from)
    }?;
    Some(dunce::canonicalize(&path).unwrap_or(path))
}

#[cfg(not(windows))]
pub fn known_folder_path(_folder: KnownFolder) -> Option<PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn component_comparisons_are_case_insensitive() {
        assert!(is_inside(
            Path::new(r"C:\Users\Me\x"),
            Path::new(r"c:\users\me")
        ));
        assert!(!is_inside(
            Path::new(r"C:\Users\Me"),
            Path::new(r"c:\users\me")
        ));
        assert!(is_within(
            Path::new(r"C:\Users\Me"),
            Path::new(r"c:\users\me")
        ));
        assert!(!is_within(
            Path::new(r"C:\Users\Melissa"),
            Path::new(r"C:\Users\Me")
        ));
    }
}
