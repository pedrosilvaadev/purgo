//! Cleaning categories, loaded from `catalog.json` (PLAN.md section 5).
//!
//! The catalog is embedded at compile time. Each entry is validated on its own: an invalid entry
//! is reported with a clear error and left out, and the remaining categories still load.

pub mod expand;

use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use specta::Type;

use expand::{EnvVars, Pattern};

const EMBEDDED_CATALOG: &str = include_str!("catalog.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum Group {
    System,
    Dev,
    Apps,
    Browsers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum CleanMode {
    /// Delete what is inside each folder, never the folder itself.
    Contents,
    /// Delete the individual files matched by the patterns.
    Files,
    /// Empty the Recycle Bin through the Windows API.
    RecycleBin,
    /// Run an external command (e.g. `docker system prune`) after confirmation.
    Command,
}

/// How much care a category deserves. UI and plan metadata only: it never relaxes the
/// `Authorizer` rules (ADR 0008).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum Risk {
    /// Caches the owning app rebuilds on its own.
    Safe,
    /// Harmless to delete, but the user may lose something (history, thumbnails, Recycle Bin).
    Caution,
    /// Needs administrator rights or runs a command.
    Advanced,
}

/// How deep a scan goes: which risk levels are included.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum ScanLevel {
    /// Safe categories only.
    #[default]
    Simple,
    /// Safe and caution categories.
    Medium,
    /// Every category.
    Complete,
}

impl ScanLevel {
    /// Whether a category with this risk is scanned at this level.
    pub fn includes(self, risk: Risk) -> bool {
        match self {
            Self::Simple => risk == Risk::Safe,
            Self::Medium => risk != Risk::Advanced,
            Self::Complete => true,
        }
    }
}

/// Catalog entry as written in JSON, before validation.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawCategory {
    id: String,
    group: Group,
    name_key: String,
    note_key: Option<String>,
    #[serde(default)]
    paths: Vec<String>,
    mode: CleanMode,
    default_checked: bool,
    requires_admin: bool,
    #[serde(default)]
    process_names: Vec<String>,
    min_age_hours: Option<u32>,
    #[serde(default)]
    exclude: Vec<String>,
    auto_safe: bool,
    risk: Risk,
    #[serde(default)]
    stop_services: Vec<String>,
    #[serde(default)]
    info_command: Vec<String>,
    #[serde(default)]
    command: Vec<String>,
    #[serde(default)]
    suggested_command: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCatalog {
    version: u32,
    categories: Vec<serde_json::Value>,
}

/// A validated category.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    pub id: String,
    pub group: Group,
    pub name_key: String,
    pub note_key: Option<String>,
    pub patterns: Vec<Pattern>,
    pub mode: CleanMode,
    pub default_checked: bool,
    pub requires_admin: bool,
    pub process_names: Vec<String>,
    pub min_age: Option<Duration>,
    /// File or folder names (wildcards allowed) skipped inside the category.
    pub exclude: Vec<String>,
    pub auto_safe: bool,
    pub risk: Risk,
    pub stop_services: Vec<String>,
    pub info_command: Vec<String>,
    pub command: Vec<String>,
    pub suggested_command: Vec<String>,
}

impl Category {
    /// Existing paths for this category on the current machine.
    pub fn resolve_paths(&self, env: &EnvVars) -> Vec<PathBuf> {
        let mut paths: Vec<PathBuf> = self
            .patterns
            .iter()
            .flat_map(|p| expand::resolve(p, env))
            .collect();
        paths.sort();
        paths.dedup();
        paths
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type, thiserror::Error)]
#[error("catalog entry {entry}: {message}")]
pub struct CatalogError {
    /// Category id, or the entry index when the id is unreadable.
    pub entry: String,
    pub message: String,
}

#[derive(Debug, Clone, Default)]
pub struct Catalog {
    pub categories: Vec<Category>,
    pub errors: Vec<CatalogError>,
}

impl Catalog {
    /// Loads the catalog compiled into the binary.
    pub fn embedded() -> Self {
        Self::from_json(EMBEDDED_CATALOG)
    }

    pub fn from_json(json: &str) -> Self {
        let raw: RawCatalog = match serde_json::from_str(json) {
            Ok(raw) => raw,
            Err(err) => {
                return Self {
                    categories: Vec::new(),
                    errors: vec![CatalogError {
                        entry: "catalog".into(),
                        message: err.to_string(),
                    }],
                }
            }
        };

        let mut catalog = Self::default();
        if raw.version != 1 {
            catalog.errors.push(CatalogError {
                entry: "catalog".into(),
                message: format!("unsupported version {}", raw.version),
            });
            return catalog;
        }

        let mut seen = HashSet::new();
        for (index, value) in raw.categories.into_iter().enumerate() {
            let fallback_id = value
                .get("id")
                .and_then(|v| v.as_str())
                .map_or_else(|| format!("#{index}"), str::to_string);
            let result = serde_json::from_value::<RawCategory>(value)
                .map_err(|e| e.to_string())
                .and_then(validate);
            match result {
                Ok(category) if !seen.insert(category.id.clone()) => {
                    catalog.errors.push(CatalogError {
                        entry: category.id,
                        message: "duplicate id".into(),
                    });
                }
                Ok(category) => catalog.categories.push(category),
                Err(message) => catalog.errors.push(CatalogError {
                    entry: fallback_id,
                    message,
                }),
            }
        }
        catalog
    }

    pub fn get(&self, id: &str) -> Option<&Category> {
        self.categories.iter().find(|c| c.id == id)
    }
}

fn validate(raw: RawCategory) -> Result<Category, String> {
    let is_kebab = !raw.id.is_empty()
        && raw
            .id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !is_kebab {
        return Err("id must be kebab-case (a-z, 0-9, -)".into());
    }
    if !raw.name_key.starts_with("category.") {
        return Err("nameKey must start with 'category.'".into());
    }
    if raw
        .note_key
        .as_deref()
        .is_some_and(|k| !k.starts_with("category."))
    {
        return Err("noteKey must start with 'category.'".into());
    }

    let mut patterns = Vec::new();
    for path in &raw.paths {
        let parsed = expand::parse(path).map_err(|e| format!("path {path:?}: {e}"))?;
        patterns.extend(parsed);
    }

    match raw.mode {
        CleanMode::Contents | CleanMode::Files if patterns.is_empty() => {
            return Err("mode contents/files needs at least one path".into());
        }
        CleanMode::RecycleBin | CleanMode::Command if !patterns.is_empty() => {
            return Err("mode recycleBin/command must not list paths".into());
        }
        CleanMode::Command if raw.command.is_empty() => {
            return Err("mode command needs a command".into());
        }
        _ => {}
    }
    if raw.mode != CleanMode::Command && (!raw.command.is_empty() || !raw.info_command.is_empty()) {
        return Err("command/infoCommand are only valid with mode command".into());
    }
    if raw.mode == CleanMode::Files
        && patterns
            .iter()
            .any(|p| p.segments.last().is_none_or(|s| s.is_empty()))
    {
        return Err("mode files needs a file name pattern".into());
    }
    if raw.min_age_hours == Some(0) {
        return Err("minAgeHours must be greater than 0".into());
    }
    if raw.auto_safe && raw.requires_admin {
        return Err("autoSafe categories must not require admin".into());
    }
    if (raw.requires_admin || raw.mode == CleanMode::Command) && raw.risk != Risk::Advanced {
        return Err("categories that need admin or run a command must be risk advanced".into());
    }
    if raw.auto_safe && raw.risk != Risk::Safe {
        return Err("autoSafe categories must be risk safe".into());
    }
    if raw.process_names.iter().any(|p| p.trim().is_empty()) {
        return Err("processNames must not contain empty names".into());
    }

    Ok(Category {
        id: raw.id,
        group: raw.group,
        name_key: raw.name_key,
        note_key: raw.note_key,
        patterns,
        mode: raw.mode,
        default_checked: raw.default_checked,
        requires_admin: raw.requires_admin,
        process_names: raw.process_names,
        min_age: raw
            .min_age_hours
            .map(|h| Duration::from_secs(u64::from(h) * 3600)),
        exclude: raw.exclude,
        auto_safe: raw.auto_safe,
        risk: raw.risk,
        stop_services: raw.stop_services,
        info_command: raw.info_command,
        command: raw.command,
        suggested_command: raw.suggested_command,
    })
}
