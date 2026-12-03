//! User settings (PLAN.md step 6.3), kept in `%APPDATA%\Purgo\settings.json`.
//!
//! A missing or unreadable file gives the defaults; unknown or missing fields take their default,
//! so files from older or newer versions still load. Every value is checked by [`Settings::sanitize`]
//! before it is used or saved. Saving writes a temporary file and renames it over the old one.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::categories::ScanLevel;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
pub enum Language {
    #[default]
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "pt-BR")]
    PtBr,
    #[serde(rename = "en")]
    En,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    #[default]
    Auto,
    Light,
    Dark,
}

/// How often the tray runs a background scan that only notifies (step 6.2).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ScanSchedule {
    #[default]
    Off,
    Weekly,
    Monthly,
}

/// Scan sizes offered in the UI, in MB.
pub const LARGE_FILE_SIZES_MB: [u32; 5] = [100, 300, 500, 1024, 5120];
/// Ages offered for node_modules, in days.
pub const NODE_MODULES_DAYS: [u32; 5] = [7, 30, 90, 180, 365];
/// Most extra folders the duplicate finder accepts.
pub const MAX_DUPLICATE_FOLDERS: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub language: Language,
    pub theme: Theme,
    /// Default size for the large files finder (one of [`LARGE_FILE_SIZES_MB`]).
    pub large_files_min_mb: u32,
    /// Default age for node_modules (one of [`NODE_MODULES_DAYS`]).
    pub node_modules_days: u32,
    /// Folders the duplicate finder searches besides Downloads, Documents and Desktop.
    pub duplicate_folders: Vec<PathBuf>,
    /// Simulation mode, restored at startup.
    pub dry_run: bool,
    /// Write each deleted path to the history.
    pub verbose_log: bool,
    /// Look for a new version at startup (step 6.4).
    pub check_updates: bool,
    /// Background scan while Purgo runs in the tray. Off by default.
    pub scheduled_scan: ScanSchedule,
    /// After a scheduled scan, clean the categories marked `autoSafe`. Off by default, and only
    /// used while `scheduled_scan` is on.
    pub auto_clean: bool,
    /// Default scan level of the Smart Scan screen. Older files without it load as `simple`.
    pub scan_level: ScanLevel,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Language::Auto,
            theme: Theme::Auto,
            large_files_min_mb: 300,
            node_modules_days: 90,
            duplicate_folders: Vec::new(),
            dry_run: false,
            verbose_log: false,
            check_updates: true,
            scheduled_scan: ScanSchedule::Off,
            auto_clean: false,
            scan_level: ScanLevel::Simple,
        }
    }
}

impl Settings {
    /// Replaces values the UI does not offer with the defaults, and keeps only distinct, absolute
    /// local-drive folders for the duplicate finder (at most [`MAX_DUPLICATE_FOLDERS`]).
    pub fn sanitize(mut self) -> Self {
        let defaults = Self::default();
        if !LARGE_FILE_SIZES_MB.contains(&self.large_files_min_mb) {
            self.large_files_min_mb = defaults.large_files_min_mb;
        }
        if !NODE_MODULES_DAYS.contains(&self.node_modules_days) {
            self.node_modules_days = defaults.node_modules_days;
        }
        let mut folders: Vec<PathBuf> = Vec::new();
        for folder in self.duplicate_folders {
            let duplicate = folders
                .iter()
                .any(|f| f.as_os_str().eq_ignore_ascii_case(folder.as_os_str()));
            if is_local_drive_path(&folder) && !duplicate && folders.len() < MAX_DUPLICATE_FOLDERS {
                folders.push(folder);
            }
        }
        self.duplicate_folders = folders;
        // Auto clean only exists together with a schedule.
        if self.scheduled_scan == ScanSchedule::Off {
            self.auto_clean = false;
        }
        self
    }
}

/// An absolute path on a local drive letter, plain or verbatim (not UNC, not a device).
pub fn is_local_drive_path(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    path.is_absolute()
        && matches!(
            path.components().next(),
            Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
        )
}

/// Reads and writes `settings.json` in one folder.
#[derive(Debug, Clone)]
pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// `%APPDATA%\Purgo\settings.json`.
    pub fn for_app_data(app_data: &Path) -> Self {
        Self::new(app_data.join("Purgo").join("settings.json"))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The saved settings, or the defaults when the file is missing or cannot be read.
    pub fn load(&self) -> Settings {
        fs::read_to_string(&self.path)
            .ok()
            .and_then(|text| serde_json::from_str::<Settings>(&text).ok())
            .unwrap_or_default()
            .sanitize()
    }

    /// Writes the settings: a temporary file first, then a rename, so a crash never leaves a
    /// half-written file.
    pub fn save(&self, settings: &Settings) -> io::Result<()> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let text = serde_json::to_string_pretty(settings).map_err(io::Error::other)?;
        let tmp = self.path.with_extension("json.tmp");
        fs::write(&tmp, text)?;
        fs::rename(&tmp, &self.path)
    }
}
