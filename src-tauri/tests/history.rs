//! Cleaning history (`history.jsonl`) and dry-run reports, inside a TempDir.

mod common;

use std::fs;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use common::{snapshot_tree, write_file};
use limpawin_lib::cancel::CancelToken;
use limpawin_lib::categories::expand::EnvVars;
use limpawin_lib::categories::Catalog;
use limpawin_lib::cleaner::{execute_plan, CleanReport, SystemOps};
use limpawin_lib::history::{plan_paths, History, HistoryEntry, HISTORY_FILE};
use limpawin_lib::plan::{build_clean_plan, CleanSelection, Destination, PlanContext, StoredPlan};
use limpawin_lib::processes::ProcessSnapshot;
use limpawin_lib::safety::{Authorizer, SafetyRoots};
use tempfile::TempDir;

struct NoOps;

impl SystemOps for NoOps {
    fn empty_recycle_bin(&self) -> Result<u64, String> {
        panic!("dry-run must not empty the Recycle Bin")
    }
    fn run_command(&self, _: &[String]) -> Result<(), String> {
        panic!("dry-run must not run commands")
    }
    fn stop_service(&self, _: &str) -> bool {
        panic!("dry-run must not stop services")
    }
    fn start_service(&self, _: &str) {}
    fn free_space(&self) -> Option<u64> {
        None
    }
}

fn profile() -> (TempDir, EnvVars) {
    let tmp = TempDir::new().unwrap();
    let env = EnvVars::fake(tmp.path());
    for dir in [
        &env.user_profile,
        &env.local_app_data,
        &env.app_data,
        &env.temp,
    ] {
        fs::create_dir_all(dir).unwrap();
    }
    (tmp, env)
}

fn plan(env: &EnvVars, ids: &[&str], dry_run: bool) -> StoredPlan {
    let auth = Authorizer::new(SafetyRoots::from_env(env));
    build_clean_plan(
        &CleanSelection {
            categories: ids.iter().map(|s| s.to_string()).collect(),
            ..CleanSelection::default()
        },
        &PlanContext {
            catalog: &Catalog::embedded(),
            env,
            authorizer: &auth,
            processes: &ProcessSnapshot::default(),
            dry_run,
            elevated: false,
            cancel: &CancelToken::new(),
        },
    )
    .unwrap()
}

fn report(dry_run: bool) -> CleanReport {
    CleanReport {
        plan_id: "p-1".into(),
        freed_bytes: 1_500,
        recycled_bytes: 0,
        free_space_delta: Some(1_400),
        deleted: 3,
        skipped: Vec::new(),
        skipped_total: 1,
        dry_run,
        cancelled: false,
        categories: vec!["npm".into()],
        destination: Destination::Permanent,
    }
}

#[test]
fn dry_run_deletes_nothing_and_the_history_says_simulation() {
    let (tmp, env) = profile();
    write_file(&env.local_app_data.join(r"npm-cache\_cacache\a"), 1_000);
    write_file(&env.app_data.join(r"Code\Cache\b"), 500);
    let before = snapshot_tree(tmp.path());

    let plan = plan(&env, &["npm", "vscode", "recycle-bin", "docker"], true);
    let report = execute_plan(&plan, &NoOps, &CancelToken::new(), &|_| {});
    assert_eq!(
        snapshot_tree(tmp.path()),
        before,
        "nothing disappears in dry-run"
    );

    let history = History::for_local_app_data(&env.local_app_data);
    history
        .append(&HistoryEntry::from_report(&report, SystemTime::now(), None))
        .unwrap();
    let entries = history.recent(10).unwrap();
    assert_eq!(entries.len(), 1);
    assert!(entries[0].dry_run, "the record says it was a simulation");
    assert_eq!(entries[0].freed_bytes, 1_500);
    assert_eq!(entries[0].categories.len(), 4);
}

#[test]
fn history_lives_in_the_limpawin_folder() {
    let (_tmp, env) = profile();
    let history = History::for_local_app_data(&env.local_app_data);
    assert_eq!(
        history.path(),
        env.local_app_data.join("LimpaWin").join(HISTORY_FILE)
    );
}

#[test]
fn entries_are_appended_and_read_newest_first() {
    let tmp = TempDir::new().unwrap();
    let history = History::in_dir(&tmp.path().join("nested"));
    let t0 = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    for i in 0..3 {
        let mut entry = HistoryEntry::from_report(&report(false), t0, None);
        entry.plan_id = format!("p-{i}");
        history.append(&entry).unwrap();
    }

    let text = fs::read_to_string(history.path()).unwrap();
    assert_eq!(text.lines().count(), 3, "one JSON line per cleanup");

    let ids: Vec<_> = history
        .recent(2)
        .unwrap()
        .into_iter()
        .map(|e| e.plan_id)
        .collect();
    assert_eq!(ids, ["p-2", "p-1"]);
}

#[test]
fn entry_keeps_date_categories_bytes_and_destination() {
    let at = UNIX_EPOCH + Duration::from_millis(1_700_000_000_123);
    let entry = HistoryEntry::from_report(&report(false), at, None);
    let json = serde_json::to_value(&entry).unwrap();
    assert_eq!(json["atMs"], 1_700_000_000_123u64);
    assert_eq!(json["categories"][0], "npm");
    assert_eq!(json["freedBytes"], 1_500);
    assert_eq!(json["destination"], "permanent");
    assert_eq!(json["dryRun"], false);
    assert!(
        json.get("paths").is_none(),
        "paths only with the detailed log"
    );
}

#[test]
fn detailed_log_records_the_plan_targets() {
    let (_tmp, env) = profile();
    write_file(&env.local_app_data.join(r"npm-cache\_cacache\a"), 10);
    let plan = plan(&env, &["npm"], true);
    let paths = plan_paths(&plan);
    assert_eq!(paths.len(), 1);
    assert!(paths[0].ends_with(r"npm-cache\_cacache\a"));

    let entry = HistoryEntry::from_report(&report(true), SystemTime::now(), Some(paths));
    let json = serde_json::to_value(&entry).unwrap();
    assert_eq!(json["paths"].as_array().unwrap().len(), 1);
}

#[test]
fn unreadable_lines_are_skipped_and_missing_file_is_empty() {
    let tmp = TempDir::new().unwrap();
    let history = History::in_dir(tmp.path());
    assert!(history.recent(10).unwrap().is_empty());

    history
        .append(&HistoryEntry::from_report(
            &report(false),
            SystemTime::now(),
            None,
        ))
        .unwrap();
    let mut text = fs::read_to_string(history.path()).unwrap();
    text.push_str("{not json\n");
    fs::write(history.path(), text).unwrap();
    assert_eq!(history.recent(10).unwrap().len(), 1);
}
