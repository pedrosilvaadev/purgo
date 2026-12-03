//! Clean plans (PLAN.md section 3, data flow steps 4 to 6).
//!
//! The backend builds and validates the plan: every target is authorized by the safety module
//! here, and the authorized paths stay in memory. The UI only receives a summary and an id, and
//! execution accepts nothing but an id issued here. Plans expire after 10 minutes and can be
//! executed once. Nothing in this module deletes files.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::cancel::CancelToken;
use crate::categories::expand::{wildcard_match, EnvVars};
use crate::categories::{Catalog, Category, CleanMode, Risk};
use crate::processes::ProcessSnapshot;
use crate::safety::{AuthorizedPath, Authorizer, DeleteContext, Denied};
use crate::scanner::size::{dir_size, SizeOptions};

pub const PLAN_TTL: Duration = Duration::from_secs(10 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Destination {
    RecycleBin,
    Permanent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum UserItemKind {
    LargeFile,
    Duplicate,
    NodeModules,
}

/// A file or folder the user picked on the Large files, Duplicates or node_modules screens.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UserItem {
    pub path: PathBuf,
    pub kind: UserItemKind,
}

/// A direct child of a category folder the user unchecked. It can only shrink the plan.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ExcludedPath {
    pub category_id: String,
    pub path: PathBuf,
}

/// What the user checked in the UI.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CleanSelection {
    #[serde(default)]
    pub categories: Vec<String>,
    /// Children of Contents-mode categories to leave out. Paths that are not a direct child of
    /// a folder of that category match nothing and are ignored.
    #[serde(default)]
    pub excluded_paths: Vec<ExcludedPath>,
    #[serde(default)]
    pub items: Vec<UserItem>,
    /// Delete user-picked files permanently instead of sending them to the Recycle Bin.
    #[serde(default)]
    pub permanent_user_files: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum WarningCode {
    /// The app that owns the category is running: locked files will be skipped.
    AppRunning,
    /// The category needs administrator rights.
    RequiresAdmin,
    /// Some paths were refused by the safety rules and will not be touched.
    PathsDenied,
    /// The category id is not in the catalog.
    UnknownCategory,
    /// Nothing to clean was found.
    Empty,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlanWarning {
    pub code: WarningCode,
    pub category_id: Option<String>,
    pub detail: Option<String>,
}

/// One line of the plan summary shown to the user.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlanItemSummary {
    /// Category id, or `None` for user-picked items.
    pub category_id: Option<String>,
    pub name_key: Option<String>,
    /// For user-picked items, the path being deleted.
    pub path: Option<PathBuf>,
    pub mode: Option<CleanMode>,
    /// Catalog risk of the category. `None` for user-picked items: the user chose each one
    /// explicitly, so there is no category level to show.
    pub risk: Option<Risk>,
    #[specta(type = specta_typescript::Number)]
    pub bytes: u64,
    #[specta(type = specta_typescript::Number)]
    pub files: u64,
    pub destination: Destination,
    /// Targets refused by the safety rules.
    pub denied: u32,
    /// Children the user left out of this category.
    pub excluded_count: u32,
    /// Children of this category, left out or not (`excluded_count` of them are not cleaned).
    pub item_count: u32,
}

/// The plan as sent to the UI.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CleanPlan {
    pub id: String,
    pub items: Vec<PlanItemSummary>,
    #[specta(type = specta_typescript::Number)]
    pub total_bytes: u64,
    /// `Permanent` if any item is deleted permanently: the UI then requires press-and-hold.
    pub destination: Destination,
    pub warnings: Vec<PlanWarning>,
    pub dry_run: bool,
    pub expires_in_secs: u32,
}

/// One target, authorized at plan time.
#[derive(Debug, Clone)]
pub struct WorkTarget {
    pub item: AuthorizedPath,
    pub bytes: u64,
    pub files: u64,
}

/// Executable part of a plan item. Never leaves the backend.
#[derive(Debug, Clone)]
pub struct WorkItem {
    pub category_id: Option<String>,
    pub kind: WorkKind,
    pub destination: Destination,
    pub targets: Vec<WorkTarget>,
}

#[derive(Debug, Clone)]
pub enum WorkKind {
    /// Catalog category. `scope` is kept so files inside a target can be authorized again
    /// (age-filtered cleanups delete file by file).
    Category {
        scope: Vec<PathBuf>,
        mode: CleanMode,
        min_age: Option<Duration>,
        exclude: Vec<String>,
        command: Vec<String>,
        stop_services: Vec<String>,
    },
    User(UserItemKind),
}

#[derive(Debug, Clone)]
pub struct StoredPlan {
    pub summary: CleanPlan,
    pub work: Vec<WorkItem>,
    created: Instant,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type, thiserror::Error)]
#[serde(rename_all = "camelCase")]
pub enum PlanError {
    #[error("unknown or already executed plan")]
    Unknown,
    #[error("plan expired, build a new one")]
    Expired,
    #[error("plan building cancelled")]
    Cancelled,
    #[error("an excluded item no longer matches the category, analyse again")]
    ExclusionMismatch,
}

/// Plans waiting for confirmation, by id.
#[derive(Debug, Default)]
pub struct PlanStore {
    plans: Mutex<HashMap<String, StoredPlan>>,
}

impl PlanStore {
    pub fn insert(&self, plan: StoredPlan) {
        if let Ok(mut plans) = self.plans.lock() {
            let now = Instant::now();
            plans.retain(|_, p| now.duration_since(p.created) < PLAN_TTL);
            plans.insert(plan.summary.id.clone(), plan);
        }
    }

    /// Removes and returns the plan: a plan runs at most once.
    pub fn take(&self, id: &str) -> Result<StoredPlan, PlanError> {
        self.take_at(id, Instant::now())
    }

    /// Like [`PlanStore::take`] with an explicit clock, for tests.
    pub fn take_at(&self, id: &str, now: Instant) -> Result<StoredPlan, PlanError> {
        let mut plans = self.plans.lock().map_err(|_| PlanError::Unknown)?;
        let plan = plans.remove(id).ok_or(PlanError::Unknown)?;
        if now.saturating_duration_since(plan.created) >= PLAN_TTL {
            return Err(PlanError::Expired);
        }
        Ok(plan)
    }
}

/// Everything plan building depends on, injected so tests run against a fake profile.
pub struct PlanContext<'a> {
    pub catalog: &'a Catalog,
    pub env: &'a EnvVars,
    pub authorizer: &'a Authorizer,
    pub processes: &'a ProcessSnapshot,
    pub dry_run: bool,
    /// Running as administrator: admin-only categories no longer get a warning.
    pub elevated: bool,
    pub cancel: &'a CancelToken,
}

/// Builds and validates a plan. The result is stored by the caller with [`PlanStore::insert`].
pub fn build_clean_plan(
    selection: &CleanSelection,
    ctx: &PlanContext,
) -> Result<StoredPlan, PlanError> {
    let mut work = Vec::new();
    let mut summaries = Vec::new();
    let mut warnings = Vec::new();

    // An exclusion for a category that is not being cleaned cannot be honoured: fail closed.
    if selection
        .excluded_paths
        .iter()
        .any(|e| !selection.categories.contains(&e.category_id))
    {
        return Err(PlanError::ExclusionMismatch);
    }

    for id in &selection.categories {
        if ctx.cancel.is_cancelled() {
            return Err(PlanError::Cancelled);
        }
        let Some(category) = ctx.catalog.get(id) else {
            warnings.push(warning(WarningCode::UnknownCategory, Some(id), None));
            continue;
        };
        let excluded: HashSet<String> = selection
            .excluded_paths
            .iter()
            .filter(|e| e.category_id == *id)
            .map(|e| path_key(&e.path))
            .collect();
        let (item, summary) = plan_category(category, &excluded, ctx, &mut warnings)?;
        work.push(item);
        summaries.push(summary);
    }

    for user_item in &selection.items {
        if ctx.cancel.is_cancelled() {
            return Err(PlanError::Cancelled);
        }
        let (item, summary) = plan_user_item(user_item, selection.permanent_user_files, ctx);
        if summary.denied > 0 {
            warnings.push(warning(
                WarningCode::PathsDenied,
                None,
                Some(user_item.path.display().to_string()),
            ));
        }
        work.push(item);
        summaries.push(summary);
    }

    let total_bytes = summaries.iter().map(|s| s.bytes).sum();
    let destination = if summaries
        .iter()
        .any(|s| s.destination == Destination::Permanent)
    {
        Destination::Permanent
    } else {
        Destination::RecycleBin
    };
    let api_driven = |w: &WorkItem| {
        matches!(
            &w.kind,
            WorkKind::Category {
                mode: CleanMode::RecycleBin | CleanMode::Command,
                ..
            }
        )
    };
    if work.iter().all(|w| w.targets.is_empty() && !api_driven(w)) {
        warnings.push(warning(WarningCode::Empty, None, None));
    }

    Ok(StoredPlan {
        summary: CleanPlan {
            id: uuid::Uuid::new_v4().to_string(),
            items: summaries,
            total_bytes,
            destination,
            warnings,
            dry_run: ctx.dry_run,
            expires_in_secs: u32::try_from(PLAN_TTL.as_secs()).unwrap_or(u32::MAX),
        },
        work,
        created: Instant::now(),
    })
}

/// Comparison key of a path: no verbatim prefix, one separator, no trailing separator, lowercase
/// (Windows paths are case-insensitive).
fn path_key(path: &Path) -> String {
    let text = path.to_string_lossy().replace('/', "\\");
    let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
    text.trim_end_matches('\\').to_lowercase()
}

fn plan_category(
    category: &Category,
    excluded: &HashSet<String>,
    ctx: &PlanContext,
    warnings: &mut Vec<PlanWarning>,
) -> Result<(WorkItem, PlanItemSummary), PlanError> {
    let id = category.id.as_str();
    if let Some(process) = ctx.processes.running(&category.process_names).first() {
        warnings.push(warning(
            WarningCode::AppRunning,
            Some(id),
            Some(process.clone()),
        ));
    }
    if category.requires_admin && !ctx.elevated {
        warnings.push(warning(WarningCode::RequiresAdmin, Some(id), None));
    }

    let scope = category.resolve_paths(ctx.env);
    let delete_ctx = DeleteContext::Category {
        scope: &scope,
        mode: category.mode,
    };
    let size_opts = SizeOptions {
        min_age: category.min_age,
        exclude: category.exclude.clone(),
    };

    // Candidates: the children of each folder (Contents) or the matched files (Files).
    let candidates: Vec<PathBuf> = match category.mode {
        CleanMode::Contents => scope
            .iter()
            .filter_map(|dir| fs::read_dir(dir).ok())
            .flat_map(|entries| entries.flatten())
            .filter(|e| {
                let name = e.file_name();
                !category
                    .exclude
                    .iter()
                    .any(|p| wildcard_match(p, &name.to_string_lossy()))
            })
            .map(|e| e.path())
            .collect(),
        CleanMode::Files => scope.clone(),
        CleanMode::RecycleBin | CleanMode::Command => Vec::new(),
    };

    let mut targets = Vec::new();
    let mut denied: Vec<Denied> = Vec::new();
    let mut excluded_count = 0u32;
    let mut matched: HashSet<String> = HashSet::new();
    for path in candidates {
        // Only Contents children can be left out, and only the listed candidates are matched,
        // so an exclusion can never widen the plan.
        let key = path_key(&path);
        if category.mode == CleanMode::Contents && excluded.contains(&key) {
            excluded_count += 1;
            matched.insert(key);
            continue;
        }
        match ctx.authorizer.authorize(&path, &delete_ctx) {
            Ok(item) => {
                let size = dir_size(item.as_path(), &size_opts, ctx.cancel).unwrap_or_default();
                if size.files > 0 || size.skipped_recent == 0 {
                    targets.push(WorkTarget {
                        item,
                        bytes: size.bytes,
                        files: size.files,
                    });
                }
            }
            // A file removed since it was listed is simply gone.
            Err(Denied::NotFound) => {}
            Err(reason) => denied.push(reason),
        }
    }
    // Fail closed: an exclusion that matches nothing means the list the user saw is stale, and
    // the child they chose to keep might be deleted.
    if excluded.iter().any(|key| !matched.contains(key)) {
        return Err(PlanError::ExclusionMismatch);
    }
    if !denied.is_empty() {
        warnings.push(warning(
            WarningCode::PathsDenied,
            Some(id),
            Some(denied[0].to_string()),
        ));
    }

    let summary = PlanItemSummary {
        category_id: Some(category.id.clone()),
        name_key: Some(category.name_key.clone()),
        path: None,
        mode: Some(category.mode),
        risk: Some(category.risk),
        bytes: targets.iter().map(|t| t.bytes).sum(),
        files: targets.iter().map(|t| t.files).sum(),
        // Caches go straight away: sending them to the Recycle Bin frees no space.
        destination: Destination::Permanent,
        denied: u32::try_from(denied.len()).unwrap_or(u32::MAX),
        excluded_count,
        item_count: u32::try_from(targets.len())
            .unwrap_or(u32::MAX)
            .saturating_add(excluded_count),
    };
    let item = WorkItem {
        category_id: Some(category.id.clone()),
        kind: WorkKind::Category {
            scope,
            mode: category.mode,
            min_age: category.min_age,
            exclude: category.exclude.clone(),
            command: category.command.clone(),
            stop_services: category.stop_services.clone(),
        },
        destination: Destination::Permanent,
        targets,
    };
    Ok((item, summary))
}

fn plan_user_item(
    user_item: &UserItem,
    permanent_user_files: bool,
    ctx: &PlanContext,
) -> (WorkItem, PlanItemSummary) {
    let delete_ctx = match user_item.kind {
        UserItemKind::LargeFile => DeleteContext::LargeFile,
        UserItemKind::Duplicate => DeleteContext::Duplicate,
        UserItemKind::NodeModules => DeleteContext::NodeModules,
    };
    let destination = match user_item.kind {
        // node_modules are rebuilt with `pnpm install`: delete them for real.
        UserItemKind::NodeModules => Destination::Permanent,
        _ if permanent_user_files => Destination::Permanent,
        _ => Destination::RecycleBin,
    };

    let mut targets = Vec::new();
    let mut denied = 0;
    match ctx.authorizer.authorize(&user_item.path, &delete_ctx) {
        Ok(item) => {
            let size =
                dir_size(item.as_path(), &SizeOptions::default(), ctx.cancel).unwrap_or_default();
            targets.push(WorkTarget {
                item,
                bytes: size.bytes,
                files: size.files,
            });
        }
        Err(_) => denied = 1,
    }

    let summary = PlanItemSummary {
        category_id: None,
        name_key: None,
        path: Some(user_item.path.clone()),
        mode: None,
        risk: None,
        bytes: targets.iter().map(|t| t.bytes).sum(),
        files: targets.iter().map(|t| t.files).sum(),
        destination,
        denied,
        excluded_count: 0,
        item_count: 1,
    };
    let item = WorkItem {
        category_id: None,
        kind: WorkKind::User(user_item.kind),
        destination,
        targets,
    };
    (item, summary)
}

fn warning(code: WarningCode, category: Option<&str>, detail: Option<String>) -> PlanWarning {
    PlanWarning {
        code,
        category_id: category.map(str::to_string),
        detail,
    }
}
