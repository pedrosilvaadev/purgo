mod common;

use std::collections::HashSet;
use std::sync::Mutex;

use common::write_file;
use purgo_lib::cancel::CancelToken;
use purgo_lib::categories::expand::EnvVars;
use purgo_lib::categories::{Catalog, Risk, ScanLevel};
use purgo_lib::processes::ProcessSnapshot;
use purgo_lib::scanner::categories::{scan_categories, RecycleBinProbe, ScanProgress};
use purgo_lib::scanner::ScanError;
use tempfile::TempDir;

struct FakeRecycleBin(u64, u64);
impl RecycleBinProbe for FakeRecycleBin {
    fn size(&self) -> Option<(u64, u64)> {
        Some((self.0, self.1))
    }
}

fn fake_profile() -> (TempDir, EnvVars) {
    let tmp = TempDir::new().unwrap();
    let env = EnvVars::fake(tmp.path());
    write_file(&env.local_app_data.join(r"npm-cache\_cacache\a"), 1_000);
    write_file(&env.app_data.join(r"npm-cache\_cacache\b"), 500);
    write_file(&env.app_data.join(r"Code\CachedData\x"), 300);
    write_file(&env.app_data.join(r"Code\User\settings.json"), 9_999);
    write_file(
        &env.local_app_data
            .join(r"Google\Chrome\User Data\Default\Cache\c"),
        200,
    );
    write_file(
        &env.local_app_data
            .join(r"Google\Chrome\User Data\Default\Cookies"),
        9_999,
    );
    (tmp, env)
}

#[test]
fn scans_a_fake_profile_with_ordered_progress() {
    let (_tmp, env) = fake_profile();
    let catalog = Catalog::embedded();
    let events = Mutex::new(Vec::<ScanProgress>::new());

    let results = scan_categories(
        &catalog,
        ScanLevel::Complete,
        &env,
        &FakeRecycleBin(4_096, 2),
        &ProcessSnapshot::default(),
        &CancelToken::new(),
        &|p| events.lock().unwrap().push(p),
    )
    .unwrap();

    let events = events.into_inner().unwrap();
    let total = catalog.categories.len();
    assert_eq!(events.len(), total);
    let done: Vec<u32> = events.iter().map(|e| e.done).collect();
    assert_eq!(done, (1..=total as u32).collect::<Vec<_>>());
    assert!(events.iter().all(|e| e.total == total as u32));
    let ids: HashSet<_> = events.iter().map(|e| e.category_id.as_str()).collect();
    assert_eq!(ids.len(), total, "every category reports exactly once");

    let bytes = |id: &str| results.iter().find(|r| r.id == id).unwrap().bytes;
    assert_eq!(bytes("npm"), 1_500);
    assert_eq!(bytes("vscode"), 300, "settings.json is not a cache");
    assert_eq!(bytes("chrome"), 200, "Cookies are never counted");
    assert_eq!(bytes("recycle-bin"), 4_096);
    assert_eq!(bytes("nuget"), 0);

    // Results are sorted by size, largest first.
    assert!(results.windows(2).all(|w| w[0].bytes >= w[1].bytes));
    // Progress payloads match the final results.
    let npm_event = events.iter().find(|e| e.category_id == "npm").unwrap();
    assert_eq!(npm_event.bytes, 1_500);
}

#[test]
fn scan_never_deletes_anything() {
    let (tmp, env) = fake_profile();
    let before = common::snapshot_tree(tmp.path());
    scan_categories(
        &Catalog::embedded(),
        ScanLevel::Complete,
        &env,
        &FakeRecycleBin(0, 0),
        &ProcessSnapshot::default(),
        &CancelToken::new(),
        &|_| {},
    )
    .unwrap();
    assert_eq!(common::snapshot_tree(tmp.path()), before);
}

#[test]
fn cancelled_scan_is_reported() {
    let (_tmp, env) = fake_profile();
    let cancel = CancelToken::new();
    cancel.cancel();
    let err = scan_categories(
        &Catalog::embedded(),
        ScanLevel::Complete,
        &env,
        &FakeRecycleBin(0, 0),
        &ProcessSnapshot::default(),
        &cancel,
        &|_| {},
    )
    .unwrap_err();
    assert!(matches!(err, ScanError::Cancelled));
}

#[test]
fn running_app_unchecks_its_category() {
    let (_tmp, env) = fake_profile();
    let results = scan_categories(
        &Catalog::embedded(),
        ScanLevel::Complete,
        &env,
        &FakeRecycleBin(0, 0),
        &ProcessSnapshot::from_names(["Code.exe"]),
        &CancelToken::new(),
        &|_| {},
    )
    .unwrap();
    let vscode = results.iter().find(|r| r.id == "vscode").unwrap();
    assert!(!vscode.default_checked);
    assert_eq!(vscode.blocked_by_process.as_deref(), Some("Code"));
    let npm = results.iter().find(|r| r.id == "npm").unwrap();
    assert!(npm.default_checked && npm.blocked_by_process.is_none());
}

#[test]
fn level_filters_which_categories_are_scanned() {
    let (_tmp, env) = fake_profile();
    let catalog = Catalog::embedded();
    let scan = |level| {
        let events = Mutex::new(0u32);
        let results = scan_categories(
            &catalog,
            level,
            &env,
            &FakeRecycleBin(4_096, 2),
            &ProcessSnapshot::default(),
            &CancelToken::new(),
            &|p| *events.lock().unwrap() = p.total,
        )
        .unwrap();
        (results, events.into_inner().unwrap())
    };
    let ids = |r: &[purgo_lib::scanner::categories::CategoryResult]| {
        r.iter().map(|c| c.id.clone()).collect::<HashSet<_>>()
    };

    let (simple, simple_total) = scan(ScanLevel::Simple);
    assert!(simple.iter().all(|r| r.risk == Risk::Safe));
    assert_eq!(simple_total as usize, simple.len());
    assert!(ids(&simple).contains("npm"));
    assert!(!ids(&simple).contains("recycle-bin"));
    assert!(!ids(&simple).contains("windows-temp"));

    let (medium, _) = scan(ScanLevel::Medium);
    assert!(medium.iter().all(|r| r.risk != Risk::Advanced));
    assert!(ids(&medium).contains("recycle-bin"));
    assert!(!ids(&medium).contains("docker"));

    let (complete, _) = scan(ScanLevel::Complete);
    assert_eq!(complete.len(), catalog.categories.len());
    assert!(ids(&simple).is_subset(&ids(&medium)));
    assert!(ids(&medium).is_subset(&ids(&complete)));
}
