mod common;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use common::{make_junction, snapshot_tree, write_file};
use limpawin_lib::cancel::CancelToken;
use limpawin_lib::categories::expand::EnvVars;
use limpawin_lib::categories::Catalog;
use limpawin_lib::plan::{
    build_clean_plan, CleanSelection, Destination, PlanContext, PlanError, PlanStore, UserItem,
    UserItemKind, WarningCode, PLAN_TTL,
};
use limpawin_lib::processes::ProcessSnapshot;
use limpawin_lib::safety::{Authorizer, SafetyRoots};
use tempfile::TempDir;

struct Fixture {
    _tmp: TempDir,
    env: EnvVars,
    catalog: Catalog,
    auth: Authorizer,
}

impl Fixture {
    fn new() -> Self {
        let tmp = TempDir::new().unwrap();
        let env = EnvVars::fake(tmp.path());
        write_file(
            &env.local_app_data.join(r"npm-cache\_cacache\index\a"),
            1_000,
        );
        write_file(
            &env.local_app_data.join(r"npm-cache\_cacache\content\b"),
            500,
        );
        write_file(&env.app_data.join(r"Code\CachedData\x"), 300);
        write_file(&env.temp.join("fresh.tmp"), 50);
        write_file(&env.user_profile.join(r"Documents\big.iso"), 4_000);
        write_file(
            &env.user_profile.join(r"Documents\app\node_modules\m\i.js"),
            70,
        );
        write_file(&env.user_profile.join(r".ssh\id_ed25519"), 10);
        let auth = Authorizer::new(SafetyRoots::from_env(&env));
        Self {
            _tmp: tmp,
            env,
            catalog: Catalog::embedded(),
            auth,
        }
    }

    fn build(
        &self,
        selection: &CleanSelection,
        processes: &ProcessSnapshot,
    ) -> limpawin_lib::plan::StoredPlan {
        self.build_as(selection, processes, false)
    }

    fn build_as(
        &self,
        selection: &CleanSelection,
        processes: &ProcessSnapshot,
        elevated: bool,
    ) -> limpawin_lib::plan::StoredPlan {
        build_clean_plan(
            selection,
            &PlanContext {
                catalog: &self.catalog,
                env: &self.env,
                authorizer: &self.auth,
                processes,
                dry_run: false,
                elevated,
                cancel: &CancelToken::new(),
            },
        )
        .unwrap()
    }
}

fn categories(ids: &[&str]) -> CleanSelection {
    CleanSelection {
        categories: ids.iter().map(|s| s.to_string()).collect(),
        ..CleanSelection::default()
    }
}

#[test]
fn plans_categories_with_totals_and_permanent_destination() {
    let f = Fixture::new();
    let plan = f.build(&categories(&["npm", "vscode"]), &ProcessSnapshot::default());
    assert_eq!(plan.summary.total_bytes, 1_800);
    assert_eq!(plan.summary.destination, Destination::Permanent);
    assert_eq!(plan.summary.items.len(), 2);
    // npm: the two children of _cacache, never _cacache itself.
    let npm = &plan.work[0];
    assert_eq!(npm.targets.len(), 2);
    assert!(npm
        .targets
        .iter()
        .all(|t| t.item.as_path().parent().unwrap().ends_with("_cacache")));
}

#[test]
fn recent_temp_files_are_left_out() {
    let f = Fixture::new();
    let plan = f.build(&categories(&["user-temp"]), &ProcessSnapshot::default());
    assert!(plan.work[0].targets.is_empty());
    assert_eq!(plan.summary.total_bytes, 0);
}

#[test]
fn running_app_and_admin_produce_warnings() {
    let f = Fixture::new();
    let plan = f.build(
        &categories(&["vscode", "windows-temp"]),
        &ProcessSnapshot::from_names(["Code.exe"]),
    );
    let codes: Vec<_> = plan
        .summary
        .warnings
        .iter()
        .map(|w| (w.code, w.category_id.clone()))
        .collect();
    assert!(codes.contains(&(WarningCode::AppRunning, Some("vscode".into()))));
    assert!(codes.contains(&(WarningCode::RequiresAdmin, Some("windows-temp".into()))));
}

#[test]
fn no_admin_warning_when_already_elevated() {
    let f = Fixture::new();
    let plan = f.build_as(
        &categories(&["windows-temp"]),
        &ProcessSnapshot::default(),
        true,
    );
    assert!(plan
        .summary
        .warnings
        .iter()
        .all(|w| w.code != WarningCode::RequiresAdmin));
}

#[test]
fn unknown_category_is_a_warning_not_a_target() {
    let f = Fixture::new();
    let plan = f.build(
        &categories(&["does-not-exist"]),
        &ProcessSnapshot::default(),
    );
    assert!(plan.work.is_empty());
    assert!(plan
        .summary
        .warnings
        .iter()
        .any(|w| w.code == WarningCode::UnknownCategory));
}

#[test]
fn empty_selection_warns_empty() {
    let f = Fixture::new();
    let plan = f.build(&CleanSelection::default(), &ProcessSnapshot::default());
    assert!(plan
        .summary
        .warnings
        .iter()
        .any(|w| w.code == WarningCode::Empty));
}

#[test]
fn junction_inside_a_cache_is_denied_and_reported() {
    let f = Fixture::new();
    make_junction(
        &f.env.local_app_data.join(r"npm-cache\_cacache\evil"),
        &f.env.user_profile.join("Documents"),
    );
    let plan = f.build(&categories(&["npm"]), &ProcessSnapshot::default());
    assert_eq!(plan.work[0].targets.len(), 2);
    assert_eq!(plan.summary.items[0].denied, 1);
    assert!(plan
        .summary
        .warnings
        .iter()
        .any(|w| w.code == WarningCode::PathsDenied));
}

#[test]
fn user_files_go_to_recycle_bin_by_default() {
    let f = Fixture::new();
    let selection = CleanSelection {
        items: vec![UserItem {
            path: f.env.user_profile.join(r"Documents\big.iso"),
            kind: UserItemKind::LargeFile,
        }],
        ..CleanSelection::default()
    };
    let plan = f.build(&selection, &ProcessSnapshot::default());
    assert_eq!(plan.summary.destination, Destination::RecycleBin);
    assert_eq!(plan.summary.total_bytes, 4_000);

    let permanent = CleanSelection {
        permanent_user_files: true,
        ..selection
    };
    let plan = f.build(&permanent, &ProcessSnapshot::default());
    assert_eq!(plan.summary.destination, Destination::Permanent);
}

#[test]
fn node_modules_are_deleted_permanently() {
    let f = Fixture::new();
    let selection = CleanSelection {
        items: vec![UserItem {
            path: f.env.user_profile.join(r"Documents\app\node_modules"),
            kind: UserItemKind::NodeModules,
        }],
        ..CleanSelection::default()
    };
    let plan = f.build(&selection, &ProcessSnapshot::default());
    assert_eq!(plan.summary.destination, Destination::Permanent);
    assert_eq!(plan.summary.total_bytes, 70);
}

#[test]
fn denied_user_items_are_not_planned() {
    let f = Fixture::new();
    let selection = CleanSelection {
        items: vec![UserItem {
            path: f.env.user_profile.join(r".ssh\id_ed25519"),
            kind: UserItemKind::LargeFile,
        }],
        ..CleanSelection::default()
    };
    let plan = f.build(&selection, &ProcessSnapshot::default());
    assert!(plan.work[0].targets.is_empty());
    assert_eq!(plan.summary.items[0].denied, 1);
}

#[test]
fn building_a_plan_deletes_nothing() {
    let f = Fixture::new();
    let root: PathBuf = f
        .env
        .user_profile
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .into();
    let before = snapshot_tree(&root);
    f.build(
        &categories(&["npm", "vscode", "user-temp"]),
        &ProcessSnapshot::default(),
    );
    assert_eq!(snapshot_tree(&root), before);
}

#[test]
fn store_rejects_unknown_reused_and_expired_plans() {
    let f = Fixture::new();
    let store = PlanStore::default();

    assert_eq!(store.take("nope").unwrap_err(), PlanError::Unknown);

    let plan = f.build(&categories(&["npm"]), &ProcessSnapshot::default());
    let id = plan.summary.id.clone();
    store.insert(plan);
    assert!(store.take(&id).is_ok());
    assert_eq!(
        store.take(&id).unwrap_err(),
        PlanError::Unknown,
        "single use"
    );

    let plan = f.build(&categories(&["npm"]), &ProcessSnapshot::default());
    let id = plan.summary.id.clone();
    store.insert(plan);
    let later = Instant::now() + PLAN_TTL + Duration::from_secs(1);
    assert_eq!(store.take_at(&id, later).unwrap_err(), PlanError::Expired);
}
