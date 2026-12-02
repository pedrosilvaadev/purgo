//! Cleaning history (PLAN.md section 4, rule 11).
//!
//! Every executed plan, simulated or not, appends one JSON line to
//! `%LOCALAPPDATA%\LimpaWin\history.jsonl` with the date, categories, bytes and destination.
//! Individual paths are written only when the detailed log is on. The file lives in LimpaWin's
//! own folder, which the safety rules never let a cleanup touch.

use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::cleaner::CleanReport;
use crate::plan::{Destination, StoredPlan};

pub const HISTORY_FILE: &str = "history.jsonl";

/// One line of `history.jsonl`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    /// When the cleanup finished, in milliseconds since the Unix epoch.
    #[specta(type = specta_typescript::Number)]
    pub at_ms: u64,
    pub plan_id: String,
    pub categories: Vec<String>,
    pub destination: Destination,
    #[specta(type = specta_typescript::Number)]
    pub freed_bytes: u64,
    #[specta(type = specta_typescript::Number)]
    pub recycled_bytes: u64,
    #[serde(default)]
    #[specta(type = specta_typescript::Number)]
    pub free_space_delta: Option<i64>,
    #[specta(type = specta_typescript::Number)]
    pub deleted: u64,
    #[specta(type = specta_typescript::Number)]
    pub skipped_total: u64,
    /// The cleanup was a simulation: nothing was deleted.
    pub dry_run: bool,
    pub cancelled: bool,
    /// Targets of the plan. Only present when the detailed log is on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paths: Option<Vec<PathBuf>>,
}

impl HistoryEntry {
    /// Builds the entry for a finished cleanup. Pass `paths` only when the detailed log is on.
    pub fn from_report(report: &CleanReport, at: SystemTime, paths: Option<Vec<PathBuf>>) -> Self {
        let at_ms = at
            .duration_since(UNIX_EPOCH)
            .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
            .unwrap_or(0);
        Self {
            at_ms,
            plan_id: report.plan_id.clone(),
            categories: report.categories.clone(),
            destination: report.destination,
            freed_bytes: report.freed_bytes,
            recycled_bytes: report.recycled_bytes,
            free_space_delta: report.free_space_delta,
            deleted: report.deleted,
            skipped_total: report.skipped_total,
            dry_run: report.dry_run,
            cancelled: report.cancelled,
            paths,
        }
    }
}

/// Every target path of a plan, for the detailed log.
pub fn plan_paths(plan: &StoredPlan) -> Vec<PathBuf> {
    plan.work
        .iter()
        .flat_map(|w| w.targets.iter().map(|t| t.item.as_path().to_path_buf()))
        .collect()
}

/// The history file.
#[derive(Debug, Clone)]
pub struct History {
    path: PathBuf,
}

impl History {
    /// History stored in `dir` (created on the first write).
    pub fn in_dir(dir: &Path) -> Self {
        Self {
            path: dir.join(HISTORY_FILE),
        }
    }

    /// `%LOCALAPPDATA%\LimpaWin\history.jsonl`.
    pub fn for_local_app_data(local_app_data: &Path) -> Self {
        Self::in_dir(&local_app_data.join("LimpaWin"))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Appends one line. The file is opened in append mode, so earlier lines are never
    /// rewritten.
    pub fn append(&self, entry: &HistoryEntry) -> io::Result<()> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut line = serde_json::to_string(entry).map_err(io::Error::other)?;
        line.push('\n');
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        file.write_all(line.as_bytes())
    }

    /// The last `limit` entries, newest first. Unreadable lines are skipped; a missing file is
    /// an empty history.
    pub fn recent(&self, limit: usize) -> io::Result<Vec<HistoryEntry>> {
        let file = match fs::File::open(&self.path) {
            Ok(file) => file,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(err) => return Err(err),
        };
        let mut entries: Vec<HistoryEntry> = BufReader::new(file)
            .lines()
            .map_while(Result::ok)
            .filter_map(|line| serde_json::from_str(&line).ok())
            .collect();
        entries.reverse();
        entries.truncate(limit);
        Ok(entries)
    }
}
