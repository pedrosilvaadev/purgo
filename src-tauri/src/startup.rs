//! Startup items (channel 9, PLAN.md step 6.1).
//!
//! Lists what starts with Windows: the `Run` keys, the Startup folders and scheduled tasks with a
//! logon trigger. Disabling is reversible and works like Task Manager: it writes the
//! `StartupApproved` value of the entry and never touches the entry itself. Nothing here deletes
//! anything. Scheduled tasks are listed read-only (ADR 0005).

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use specta::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum StartupSource {
    /// `HKCU\...\CurrentVersion\Run`
    RunUser,
    /// `HKLM\...\CurrentVersion\Run`
    RunMachine,
    /// `HKLM\SOFTWARE\WOW6432Node\...\CurrentVersion\Run` (32-bit programs)
    RunMachine32,
    /// The user's Startup folder.
    FolderUser,
    /// The Startup folder of all users.
    FolderCommon,
    /// A scheduled task with a logon trigger.
    Task,
}

impl StartupSource {
    pub const ALL: [Self; 6] = [
        Self::RunUser,
        Self::RunMachine,
        Self::RunMachine32,
        Self::FolderUser,
        Self::FolderCommon,
        Self::Task,
    ];

    fn key(self) -> &'static str {
        match self {
            Self::RunUser => "run-user",
            Self::RunMachine => "run-machine",
            Self::RunMachine32 => "run-machine32",
            Self::FolderUser => "folder-user",
            Self::FolderCommon => "folder-common",
            Self::Task => "task",
        }
    }

    /// Entries of the whole machine: changing them needs administrator rights.
    pub fn is_machine_wide(self) -> bool {
        matches!(
            self,
            Self::RunMachine | Self::RunMachine32 | Self::FolderCommon | Self::Task
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StartupItem {
    /// `<source>:<name>`, stable between calls.
    pub id: String,
    /// Registry value name, file name, or task path.
    pub name: String,
    /// Command line, shortcut path, or task action.
    pub command: String,
    pub source: StartupSource,
    pub enabled: bool,
    /// The program it starts no longer exists. Only set when that is certain.
    pub orphan: bool,
    /// The app can enable or disable it right now.
    pub can_toggle: bool,
}

/// One raw entry as read from the system, before it is judged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawEntry {
    pub name: String,
    pub command: String,
    /// For tasks: the task's own enabled flag. Otherwise `None` (StartupApproved decides).
    pub enabled: Option<bool>,
}

/// What the lister needs from Windows. The real one is [`WindowsStartup`]; tests use a fake.
pub trait StartupSystem {
    fn entries(&self, source: StartupSource) -> Vec<RawEntry>;
    /// The `StartupApproved` value of an entry, if any.
    fn approved(&self, source: StartupSource, name: &str) -> Option<Vec<u8>>;
    fn set_approved(&self, source: StartupSource, name: &str, value: &[u8]) -> Result<(), String>;
    fn env(&self, name: &str) -> Option<String>;
    fn exists(&self, path: &Path) -> bool;
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ToggleError {
    #[error("unknown startup item: {0}")]
    Unknown(String),
    #[error("this startup item cannot be changed: {0}")]
    ReadOnly(String),
    #[error("{0}")]
    Write(String),
}

/// Lists every startup item, sorted by source then name.
pub fn list_items(sys: &dyn StartupSystem, elevated: bool) -> Vec<StartupItem> {
    let mut items = Vec::new();
    for source in StartupSource::ALL {
        for raw in sys.entries(source) {
            let enabled = match (source, raw.enabled) {
                (_, Some(flag)) => flag,
                _ => sys
                    .approved(source, &raw.name)
                    .is_none_or(|value| approved_is_enabled(&value)),
            };
            let orphan = match source {
                // The file in the folder exists; a shortcut's target is not resolved.
                StartupSource::FolderUser | StartupSource::FolderCommon => false,
                _ => executable_of(&raw.command, |v| sys.env(v)).is_some_and(|p| !sys.exists(&p)),
            };
            let can_toggle =
                source != StartupSource::Task && (elevated || !source.is_machine_wide());
            items.push(StartupItem {
                id: format!("{}:{}", source.key(), raw.name),
                name: raw.name,
                command: raw.command,
                source,
                enabled,
                orphan,
                can_toggle,
            });
        }
    }
    items
}

/// Enables or disables one item by writing its `StartupApproved` value. With `write == false`
/// (simulation) it only checks that the change is allowed.
pub fn set_enabled(
    sys: &dyn StartupSystem,
    elevated: bool,
    id: &str,
    enabled: bool,
    write: bool,
) -> Result<(), ToggleError> {
    let item = list_items(sys, elevated)
        .into_iter()
        .find(|i| i.id == id)
        .ok_or_else(|| ToggleError::Unknown(id.to_string()))?;
    if !item.can_toggle {
        return Err(ToggleError::ReadOnly(id.to_string()));
    }
    if write {
        sys.set_approved(
            item.source,
            &item.name,
            &approved_value(enabled, SystemTime::now()),
        )
        .map_err(ToggleError::Write)?;
    }
    Ok(())
}

/// A `StartupApproved` value means "enabled" when its first byte is even (2 or 6); Task Manager
/// writes 3 to disable. Values too short to read count as enabled, as Windows treats them.
pub fn approved_is_enabled(value: &[u8]) -> bool {
    value.first().is_none_or(|b| b & 1 == 0)
}

/// The 12-byte `StartupApproved` value: a flag, three zero bytes, then the FILETIME of when the
/// item was disabled (zero when enabled).
pub fn approved_value(enabled: bool, now: SystemTime) -> [u8; 12] {
    let mut value = [0u8; 12];
    if enabled {
        value[0] = 2;
    } else {
        value[0] = 3;
        value[4..].copy_from_slice(&filetime(now).to_le_bytes());
    }
    value
}

/// 100 ns intervals since 1601-01-01.
fn filetime(time: SystemTime) -> u64 {
    const EPOCH_DIFF: u64 = 116_444_736_000_000_000;
    let since_unix = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    let ticks = since_unix.as_secs() * 10_000_000 + u64::from(since_unix.subsec_nanos() / 100);
    EPOCH_DIFF + ticks
}

/// The program a command line starts, when it is an absolute path: a quoted path, else
/// everything up to the first `.exe`, else the first word. `%VAR%` are expanded with `env`.
pub fn executable_of(command: &str, env: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let expanded = expand_env(command.trim(), env);
    let text = expanded.trim();
    let exe = if let Some(rest) = text.strip_prefix('"') {
        rest.split('"').next().unwrap_or(rest)
    } else if let Some(end) = text.to_ascii_lowercase().find(".exe") {
        &text[..end + 4]
    } else {
        text.split_whitespace().next().unwrap_or(text)
    };
    let path = PathBuf::from(exe);
    is_drive_path(&path).then_some(path)
}

fn is_drive_path(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    path.is_absolute()
        && matches!(
            path.components().next(),
            Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
        )
}

/// Replaces `%NAME%` with its value; unknown names stay as they are.
fn expand_env(text: &str, env: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) if end > 0 => {
                let name = &after[..end];
                match env(name) {
                    Some(value) => out.push_str(&value),
                    None => {
                        out.push('%');
                        out.push_str(name);
                        out.push('%');
                    }
                }
                rest = &after[end + 1..];
            }
            _ => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Scheduled tasks with a logon trigger from `schtasks /query /xml ONE`. Tasks under
/// `\Microsoft\` are Windows' own and are left out, as Task Manager does.
pub fn parse_tasks_xml(xml: &str) -> Vec<RawEntry> {
    let Ok(doc) = roxmltree::Document::parse(xml) else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    let mut name: Option<String> = None;
    for node in doc.root_element().children() {
        if node.is_comment() {
            name = node.text().map(|t| t.trim().to_string());
            continue;
        }
        if !node.is_element() || node.tag_name().name() != "Task" {
            continue;
        }
        let Some(task) = name.take() else { continue };
        if task.to_ascii_lowercase().starts_with("\\microsoft\\") {
            continue;
        }
        let has_logon = node
            .descendants()
            .any(|n| n.is_element() && n.tag_name().name() == "LogonTrigger");
        if !has_logon {
            continue;
        }
        let child_text = |parent: roxmltree::Node, tag: &str| {
            parent
                .children()
                .find(|c| c.is_element() && c.tag_name().name() == tag)
                .and_then(|c| c.text())
                .map(str::trim)
                .map(str::to_string)
        };
        let enabled = node
            .children()
            .find(|c| c.is_element() && c.tag_name().name() == "Settings")
            .and_then(|s| child_text(s, "Enabled"))
            .is_none_or(|v| v != "false");
        let command = node
            .descendants()
            .find(|n| n.is_element() && n.tag_name().name() == "Exec")
            .map(|exec| {
                let program = child_text(exec, "Command").unwrap_or_default();
                match child_text(exec, "Arguments") {
                    Some(args) if !args.is_empty() => {
                        let quoted = if program.contains(' ') && !program.starts_with('"') {
                            format!("\"{program}\"")
                        } else {
                            program
                        };
                        format!("{quoted} {args}")
                    }
                    _ => program,
                }
            })
            .unwrap_or_default();
        entries.push(RawEntry {
            name: task,
            command,
            enabled: Some(enabled),
        });
    }
    entries
}

/// The real system: registry, Startup folders and `schtasks.exe`.
pub struct WindowsStartup;

#[cfg(windows)]
mod windows_impl {
    use super::{RawEntry, StartupSource, StartupSystem, WindowsStartup};
    use std::path::{Path, PathBuf};
    use winreg::enums::{RegType, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE};
    use winreg::{RegKey, RegValue};

    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const RUN32: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
    const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";

    fn run_key(source: StartupSource) -> Option<(RegKey, &'static str)> {
        match source {
            StartupSource::RunUser => Some((RegKey::predef(HKEY_CURRENT_USER), RUN)),
            StartupSource::RunMachine => Some((RegKey::predef(HKEY_LOCAL_MACHINE), RUN)),
            StartupSource::RunMachine32 => Some((RegKey::predef(HKEY_LOCAL_MACHINE), RUN32)),
            _ => None,
        }
    }

    fn approved_key(source: StartupSource) -> Option<(RegKey, String)> {
        let (hive, sub) = match source {
            StartupSource::RunUser => (HKEY_CURRENT_USER, "Run"),
            StartupSource::RunMachine => (HKEY_LOCAL_MACHINE, "Run"),
            StartupSource::RunMachine32 => (HKEY_LOCAL_MACHINE, "Run32"),
            StartupSource::FolderUser => (HKEY_CURRENT_USER, "StartupFolder"),
            StartupSource::FolderCommon => (HKEY_LOCAL_MACHINE, "StartupFolder"),
            StartupSource::Task => return None,
        };
        Some((RegKey::predef(hive), format!(r"{APPROVED}\{sub}")))
    }

    fn startup_folder(common: bool) -> Option<PathBuf> {
        let base = if common {
            std::env::var_os("ProgramData")?
        } else {
            std::env::var_os("APPDATA")?
        };
        // Same relative path under %APPDATA% (user) and %ProgramData% (all users).
        Some(PathBuf::from(base).join(r"Microsoft\Windows\Start Menu\Programs\Startup"))
    }

    fn run_entries(source: StartupSource) -> Vec<RawEntry> {
        let Some((hive, path)) = run_key(source) else {
            return Vec::new();
        };
        let Ok(key) = hive.open_subkey_with_flags(path, KEY_READ) else {
            return Vec::new();
        };
        key.enum_values()
            .filter_map(Result::ok)
            .filter(|(name, _)| !name.is_empty())
            .filter_map(|(name, value)| {
                let command: String = match value.vtype {
                    RegType::REG_SZ | RegType::REG_EXPAND_SZ => value.to_string(),
                    _ => return None,
                };
                Some(RawEntry {
                    name,
                    command: command.trim_end_matches('\0').to_string(),
                    enabled: None,
                })
            })
            .collect()
    }

    fn folder_entries(common: bool) -> Vec<RawEntry> {
        let Some(folder) = startup_folder(common) else {
            return Vec::new();
        };
        let Ok(read) = std::fs::read_dir(&folder) else {
            return Vec::new();
        };
        read.filter_map(Result::ok)
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                // desktop.ini is the folder's own settings file.
                (!name.eq_ignore_ascii_case("desktop.ini")).then(|| RawEntry {
                    name,
                    command: e.path().display().to_string(),
                    enabled: None,
                })
            })
            .collect()
    }

    fn task_entries() -> Vec<RawEntry> {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let Ok(output) = std::process::Command::new("schtasks.exe")
            .args(["/query", "/xml", "ONE"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        else {
            return Vec::new();
        };
        if !output.status.success() {
            return Vec::new();
        }
        super::parse_tasks_xml(&String::from_utf8_lossy(&output.stdout))
    }

    impl StartupSystem for WindowsStartup {
        fn entries(&self, source: StartupSource) -> Vec<RawEntry> {
            match source {
                StartupSource::RunUser
                | StartupSource::RunMachine
                | StartupSource::RunMachine32 => run_entries(source),
                StartupSource::FolderUser => folder_entries(false),
                StartupSource::FolderCommon => folder_entries(true),
                StartupSource::Task => task_entries(),
            }
        }

        fn approved(&self, source: StartupSource, name: &str) -> Option<Vec<u8>> {
            let (hive, path) = approved_key(source)?;
            let key = hive.open_subkey_with_flags(path, KEY_READ).ok()?;
            let value = key.get_raw_value(name).ok()?;
            (value.vtype == RegType::REG_BINARY).then_some(value.bytes.into_owned())
        }

        fn set_approved(
            &self,
            source: StartupSource,
            name: &str,
            value: &[u8],
        ) -> Result<(), String> {
            let (hive, path) =
                approved_key(source).ok_or_else(|| "no StartupApproved key".to_string())?;
            let (key, _) = hive
                .create_subkey_with_flags(path, KEY_SET_VALUE)
                .map_err(|e| e.to_string())?;
            key.set_raw_value(
                name,
                &RegValue {
                    bytes: value.to_vec().into(),
                    vtype: RegType::REG_BINARY,
                },
            )
            .map_err(|e| e.to_string())
        }

        fn env(&self, name: &str) -> Option<String> {
            std::env::var(name).ok()
        }

        fn exists(&self, path: &Path) -> bool {
            path.exists()
        }
    }
}

#[cfg(not(windows))]
impl StartupSystem for WindowsStartup {
    fn entries(&self, _source: StartupSource) -> Vec<RawEntry> {
        Vec::new()
    }
    fn approved(&self, _source: StartupSource, _name: &str) -> Option<Vec<u8>> {
        None
    }
    fn set_approved(
        &self,
        _source: StartupSource,
        _name: &str,
        _value: &[u8],
    ) -> Result<(), String> {
        Err("not supported".into())
    }
    fn env(&self, _name: &str) -> Option<String> {
        None
    }
    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }
}
