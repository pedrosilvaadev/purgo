//! Execution of clean plans, entirely inside a TempDir with fake system operations.

mod common;

use std::fs::{self, File, OpenOptions};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use common::{make_junction, snapshot_tree, write_file};
use limpawin_lib::cancel::CancelToken;
use limpawin_lib::categories::expand::EnvVars;
use limpawin_lib::categories::Catalog;
use limpawin_lib::cleaner::{execute_plan, CleanReport, SkipKind, SystemOps};
use limpawin_lib::plan::{
    build_clean_plan, CleanSelection, PlanContext, StoredPlan, UserItem, UserItemKind,
};
use limpawin_lib::processes::ProcessSnapshot;
use limpawin_lib::safety::{Authorizer, SafetyRoots};
use tempfile::TempDir;

#[derive(Default)]
struct FakeOps {
    calls: Mutex<Vec<String>>,
}

impl FakeOps {
    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
    fn log(&self, s: String) {
        self.calls.lock().unwrap().push(s);
    }
}

impl SystemOps for FakeOps {
    fn empty_recycle_bin(&self) -> Result<u64, String> {
        self.log("empty-recycle-bin".into());
        Ok(12_345)
    }
    fn run_command(&self, command: &[String]) -> Result<(), String> {
        self.log(format!("run {}", command.join(" ")));
        Ok(())
    }
    fn stop_service(&self, name: &str) -> bool {
        self.log(format!("stop {name}"));
        true
    }
    fn start_service(&self, name: &str) {
        self.log(format!("start {name}"));
    }
    fn free_space(&self) -> Option<u64> {
        None
    }
}

struct Fixture {
    tmp: TempDir,
    env: EnvVars,
    auth: Authorizer,
    catalog: Catalog,
}

impl Fixture {
    fn new() -> Self {
        let tmp = TempDir::new().unwrap();
        let env = EnvVars::fake(tmp.path());
        for dir in [
            &env.user_profile,
            &env.local_app_data,
            &env.app_data,
            &env.temp,
            &env.windir.join("Temp"),
            &env.windir.join(r"SoftwareDistributionDownload"),
        ] {
            fs::create_dir_all(dir).unwrap();
        }
        let auth = Authorizer::new(SafetyRoots::from_env(&env));
        Self {
            tmp,
            env,
            auth,
            catalog: Catalog::embedded(),
        }
    }

    fn plan(&self, selection: CleanSelection, dry_run: bool) -> StoredPlan {
        build_clean_plan(
            &selection,
            &PlanContext {
                catalog: &self.catalog,
                env: &self.env,
                authorizer: &self.auth,
                processes: &ProcessSnapshot::default(),
                dry_run,
                elevated: false,
                cancel: &CancelToken::new(),
            },
        )
        .unwrap()
    }

    fn clean(&self, ids: &[&str], ops: &FakeOps) -> CleanReport {
        let plan = self.plan(categories(ids), false);
        execute_plan(&plan, ops, &CancelToken::new(), &|_| {})
    }
}

fn categories(ids: &[&str]) -> CleanSelection {
    CleanSelection {
        categories: ids.iter().map(|s| s.to_string()).collect(),
        ..CleanSelection::default()
    }
}

fn make_old(path: &Path) {
    let old = SystemTime::now() - Duration::from_secs(3 * 24 * 3600);
    File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(old)
        .unwrap();
}

#[test]
fn contents_mode_empties_the_cache_but_keeps_the_folder() {
    let f = Fixture::new();
    let cache = f.env.local_app_data.join(r"npm-cache\_cacache");
    write_file(&cache.join(r"index\a"), 1_000);
    write_file(&cache.join(r"content\deep\b"), 500);
    write_file(&cache.join("top.json"), 25);
    write_file(&f.env.local_app_data.join(r"npm-cache\keep-me.log"), 10);

    let report = f.clean(&["npm"], &FakeOps::default());

    assert_eq!(report.freed_bytes, 1_525);
    assert_eq!(report.deleted, 3);
    assert_eq!(report.skipped_total, 0);
    assert!(cache.is_dir(), "the category folder itself stays");
    assert_eq!(fs::read_dir(&cache).unwrap().count(), 0);
    assert!(f.env.local_app_data.join(r"npm-cache\keep-me.log").exists());
}

#[test]
fn temp_cleanup_keeps_recent_files_and_their_folders() {
    let f = Fixture::new();
    let old = f.env.temp.join("old.tmp");
    let mixed_old = f.env.temp.join(r"mixed\old.log");
    let mixed_new = f.env.temp.join(r"mixed\new.log");
    let fresh = f.env.temp.join("fresh.tmp");
    for p in [&old, &mixed_old, &mixed_new, &fresh] {
        write_file(p, 100);
    }
    make_old(&old);
    make_old(&mixed_old);

    let report = f.clean(&["user-temp"], &FakeOps::default());

    assert!(!old.exists());
    assert!(!mixed_old.exists());
    assert!(mixed_new.exists());
    assert!(fresh.exists());
    assert_eq!(report.freed_bytes, 200);
}

#[test]
fn locked_files_are_skipped_and_the_rest_is_cleaned() {
    use std::os::windows::fs::OpenOptionsExt;

    let f = Fixture::new();
    let cache = f.env.app_data.join(r"Code\CachedData");
    write_file(&cache.join(r"a\locked.bin"), 100);
    write_file(&cache.join(r"a\free.bin"), 200);
    write_file(&cache.join("other.bin"), 300);

    // Share mode 0: no other handle, delete included, may open the file.
    let _guard = OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(cache.join(r"a\locked.bin"))
        .unwrap();

    let report = f.clean(&["vscode"], &FakeOps::default());

    assert_eq!(report.freed_bytes, 500);
    assert!(cache.join(r"a\locked.bin").exists());
    assert!(!cache.join(r"a\free.bin").exists());
    assert!(report.skipped.iter().any(|s| s.kind == SkipKind::Locked));
}

#[test]
fn read_only_files_are_deleted() {
    let f = Fixture::new();
    let file = f.env.local_app_data.join(r"go-build\aa\obj");
    write_file(&file, 64);
    let mut perms = fs::metadata(&file).unwrap().permissions();
    perms.set_readonly(true);
    fs::set_permissions(&file, perms).unwrap();

    let report = f.clean(&["go-cargo"], &FakeOps::default());
    assert!(!file.exists());
    assert_eq!(report.freed_bytes, 64);
}

#[test]
fn junction_inside_a_target_is_removed_as_a_link() {
    let f = Fixture::new();
    let docs = f.env.user_profile.join("Documents");
    write_file(&docs.join("thesis.docx"), 999);
    let target = f.env.local_app_data.join(r"Yarn\Cache\pkg");
    write_file(&target.join("index.js"), 10);
    make_junction(&target.join("evil"), &docs);

    let report = f.clean(&["yarn"], &FakeOps::default());
    assert_eq!(report.skipped_total, 0, "{:?}", report.skipped);

    assert!(!target.exists());
    assert!(
        docs.join("thesis.docx").exists(),
        "the junction target survives"
    );
}

#[test]
fn files_mode_deletes_only_matched_files() {
    let f = Fixture::new();
    let explorer = f.env.local_app_data.join(r"Microsoft\Windows\Explorer");
    write_file(&explorer.join("thumbcache_256.db"), 80);
    write_file(&explorer.join("iconcache_256.db"), 80);

    let report = f.clean(&["thumbcache"], &FakeOps::default());
    assert_eq!(report.freed_bytes, 80);
    assert!(!explorer.join("thumbcache_256.db").exists());
    assert!(explorer.join("iconcache_256.db").exists());
}

#[test]
fn recycle_bin_mode_uses_the_system_api() {
    let f = Fixture::new();
    let ops = FakeOps::default();
    let report = f.clean(&["recycle-bin"], &ops);
    assert_eq!(ops.calls(), ["empty-recycle-bin"]);
    assert_eq!(report.freed_bytes, 12_345);
}

#[test]
fn command_mode_runs_the_catalog_command() {
    let f = Fixture::new();
    let ops = FakeOps::default();
    f.clean(&["docker"], &ops);
    assert_eq!(ops.calls(), ["run docker system prune --force"]);
}

#[test]
fn windows_update_pauses_its_service() {
    let f = Fixture::new();
    let download = f.env.windir.join(r"SoftwareDistribution\Download");
    write_file(&download.join(r"abc\update.cab"), 70);
    let ops = FakeOps::default();

    let report = f.clean(&["windows-update"], &ops);
    assert_eq!(ops.calls(), ["stop wuauserv", "start wuauserv"]);
    assert_eq!(report.freed_bytes, 70);
    assert!(download.is_dir());
}

#[test]
fn dry_run_deletes_nothing_and_says_so() {
    let f = Fixture::new();
    write_file(&f.env.local_app_data.join(r"npm-cache\_cacache\a"), 1_000);
    write_file(&f.env.app_data.join(r"Code\Cache\b"), 500);
    let ops = FakeOps::default();
    let before = snapshot_tree(f.tmp.path());

    let plan = f.plan(
        categories(&["npm", "vscode", "recycle-bin", "docker"]),
        true,
    );
    let report = execute_plan(&plan, &ops, &CancelToken::new(), &|_| {});

    assert!(report.dry_run);
    assert_eq!(report.freed_bytes, 1_500);
    assert_eq!(snapshot_tree(f.tmp.path()), before);
    assert!(ops.calls().is_empty(), "no system calls in dry-run");
}

#[test]
fn cancelled_cleanup_stops_before_deleting() {
    let f = Fixture::new();
    write_file(&f.env.local_app_data.join(r"npm-cache\_cacache\a"), 1_000);
    let plan = f.plan(categories(&["npm"]), false);
    let cancel = CancelToken::new();
    cancel.cancel();

    let report = execute_plan(&plan, &FakeOps::default(), &cancel, &|_| {});
    assert!(report.cancelled);
    assert!(f.env.local_app_data.join(r"npm-cache\_cacache\a").exists());
}

#[test]
fn progress_reaches_the_total() {
    let f = Fixture::new();
    for name in ["a", "b", "c"] {
        write_file(
            &f.env.local_app_data.join(r"npm-cache\_cacache").join(name),
            10,
        );
    }
    let plan = f.plan(categories(&["npm", "recycle-bin"]), false);
    let events = Mutex::new(Vec::new());
    execute_plan(&plan, &FakeOps::default(), &CancelToken::new(), &|p| {
        events.lock().unwrap().push((p.done, p.total))
    });
    let events = events.into_inner().unwrap();
    assert_eq!(events.last(), Some(&(4, 4)));
    assert!(events.windows(2).all(|w| w[0].0 < w[1].0));
}

#[test]
fn node_modules_are_removed_with_their_folder() {
    let f = Fixture::new();
    let project = f.env.user_profile.join(r"Documents\app");
    write_file(&project.join(r"node_modules\m\index.js"), 70);
    write_file(&project.join("package.json"), 5);
    let plan = f.plan(
        CleanSelection {
            items: vec![UserItem {
                path: project.join("node_modules"),
                kind: UserItemKind::NodeModules,
            }],
            ..CleanSelection::default()
        },
        false,
    );
    let report = execute_plan(&plan, &FakeOps::default(), &CancelToken::new(), &|_| {});
    assert!(!project.join("node_modules").exists());
    assert!(project.join("package.json").exists());
    assert_eq!(report.freed_bytes, 70);
}

#[test]
fn node_modules_deeper_than_260_characters_are_removed() {
    let f = Fixture::new();
    let project = f.env.user_profile.join(r"Documents\app");
    let mut deep = project.join("node_modules");
    for i in 0..12 {
        deep = deep.join(format!("a-rather-long-package-name-{i:02}"));
    }
    let file = deep.join("index.js");
    assert!(file.as_os_str().len() > 260);
    write_file(&file, 40);
    let plan = f.plan(
        CleanSelection {
            items: vec![UserItem {
                path: project.join("node_modules"),
                kind: UserItemKind::NodeModules,
            }],
            ..CleanSelection::default()
        },
        false,
    );
    let report = execute_plan(&plan, &FakeOps::default(), &CancelToken::new(), &|_| {});
    assert!(!project.join("node_modules").exists());
    assert_eq!(report.freed_bytes, 40);
    assert_eq!(report.skipped_total, 0);
}
