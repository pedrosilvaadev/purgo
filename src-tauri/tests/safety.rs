//! Safety suite (PLAN.md section 4). Every case runs against a fake profile inside a TempDir,
//! except the read-only checks against real system folders, which never delete anything.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{make_junction, try_make_dir_symlink, write_file};
use purgo_lib::categories::expand::EnvVars;
use purgo_lib::categories::{Catalog, CleanMode};
use purgo_lib::safety::{delete_permanently, Authorizer, DeleteContext, Denied, SafetyRoots};
use tempfile::TempDir;

struct Fixture {
    tmp: TempDir,
    env: EnvVars,
    auth: Authorizer,
}

impl Fixture {
    fn new() -> Self {
        let tmp = TempDir::new().unwrap();
        let env = EnvVars::fake(tmp.path());
        let p = &env.user_profile;
        for f in [
            r"Documents\report.docx",
            r"Documents\app\package.json",
            r"Documents\app\node_modules\left-pad\index.js",
            r"Desktop\note.txt",
            r"OneDrive - Personal\photo.jpg",
            r".ssh\id_ed25519",
            r".ssh\node_modules\x.js",
            r".aws\credentials",
            r"AppData\Roaming\Microsoft\Credentials\blob",
            r"AppData\Roaming\Microsoft\Protect\key",
            r"AppData\Local\Temp\old.tmp",
            r"AppData\Local\Temp\node_modules2\x.js",
            r"AppData\Local\npm-cache\_cacache\index-v5\aa",
            r"AppData\Local\Purgo\settings.json",
            r"AppData\Local\LimpaWin\history.jsonl",
            r"AppData\Roaming\LimpaWin\settings.json",
            r"AppData\Roaming\Purgo\settings.json",
            r"AppData\Local\Google\Chrome\User Data\Default\Cache\data_0",
            r"AppData\Local\Google\Chrome\User Data\Default\Cookies",
            r"AppData\Local\Microsoft\Windows\Explorer\thumbcache_256.db",
            r"AppData\Local\Microsoft\Windows\Explorer\iconcache_256.db",
            r"Downloads\big.iso",
        ] {
            write_file(&p.join(f), 16);
        }
        write_file(
            &tmp.path().join(r"Users\other\AppData\Local\Temp\x.tmp"),
            16,
        );
        write_file(&tmp.path().join(r"Users\Public\shared.txt"), 16);
        write_file(&env.windir.join(r"Temp\w.tmp"), 16);
        write_file(&env.temp.join(r"$Recycle.Bin\S-1-5\file"), 16);
        let auth = Authorizer::new(SafetyRoots::from_env(&env));
        Self { tmp, env, auth }
    }

    fn profile(&self, rel: &str) -> PathBuf {
        self.env.user_profile.join(rel)
    }

    fn check(&self, path: &Path, ctx: DeleteContext) -> Result<PathBuf, Denied> {
        self.auth
            .authorize(path, &ctx)
            .map(|a| a.as_path().to_path_buf())
    }

    fn scope(&self, id: &str) -> Vec<PathBuf> {
        Catalog::embedded()
            .get(id)
            .unwrap()
            .resolve_paths(&self.env)
    }

    fn in_category(&self, id: &str, path: &Path) -> Result<PathBuf, Denied> {
        let catalog = Catalog::embedded();
        let mode = catalog.get(id).unwrap().mode;
        let scope = self.scope(id);
        self.check(
            path,
            DeleteContext::Category {
                scope: &scope,
                mode,
            },
        )
    }
}

fn cat(scope: &[PathBuf]) -> DeleteContext<'_> {
    DeleteContext::Category {
        scope,
        mode: CleanMode::Contents,
    }
}

fn assert_denied(result: Result<PathBuf, Denied>, expected: fn(&Denied) -> bool) {
    match result {
        Ok(path) => panic!("expected denial, got authorized {}", path.display()),
        Err(err) => assert!(expected(&err), "unexpected denial: {err:?}"),
    }
}

// --- System locations -------------------------------------------------------------------------

#[test]
fn denies_drive_root() {
    let f = Fixture::new();
    assert_denied(f.check(Path::new(r"C:\"), DeleteContext::LargeFile), |e| {
        matches!(e, Denied::WrongKind(_))
    });
    assert_denied(f.check(Path::new(r"C:\"), cat(&[])), |e| {
        *e == Denied::OutsideAllowedRoots
    });
}

#[test]
fn denies_windows_folder() {
    let f = Fixture::new();
    assert_denied(f.check(Path::new(r"C:\Windows"), cat(&[])), |e| {
        *e == Denied::OutsideAllowedRoots
    });
}

#[test]
fn denies_system32() {
    let f = Fixture::new();
    let p = Path::new(r"C:\Windows\System32\kernel32.dll");
    assert_denied(f.check(p, DeleteContext::LargeFile), |e| {
        *e == Denied::OutsideAllowedRoots
    });
}

#[test]
fn denies_program_files() {
    let f = Fixture::new();
    assert_denied(f.check(Path::new(r"C:\Program Files"), cat(&[])), |e| {
        *e == Denied::OutsideAllowedRoots
    });
}

#[test]
fn real_rules_deny_system32_and_documents() {
    let auth = Authorizer::new(SafetyRoots::for_current_user().unwrap());
    let hosts = Path::new(r"C:\Windows\System32\drivers\etc\hosts");
    assert_eq!(
        auth.authorize(hosts, &DeleteContext::LargeFile)
            .unwrap_err(),
        Denied::OutsideAllowedRoots
    );
    let docs = auth.roots().user_profile.join("Documents");
    if docs.exists() {
        assert!(auth.authorize(&docs, &cat(&[])).is_err());
    }
}

// --- Allowed roots ----------------------------------------------------------------------------

#[test]
fn denies_profile_root_itself() {
    let f = Fixture::new();
    assert_eq!(
        f.check(&f.env.user_profile, cat(&[])).unwrap_err(),
        Denied::IsAllowedRoot
    );
}

#[test]
fn denies_local_app_data_root_itself() {
    let f = Fixture::new();
    assert_eq!(
        f.check(&f.env.local_app_data, cat(&[])).unwrap_err(),
        Denied::IsAllowedRoot
    );
}

#[test]
fn denies_temp_root_itself() {
    let f = Fixture::new();
    let scope = f.scope("user-temp");
    assert_eq!(
        f.check(&f.env.temp, cat(&scope)).unwrap_err(),
        Denied::IsAllowedRoot
    );
}

#[test]
fn denies_windows_temp_root_but_allows_its_contents() {
    let f = Fixture::new();
    let scope = f.scope("windows-temp");
    assert_eq!(
        f.check(&f.env.windir.join("Temp"), cat(&scope))
            .unwrap_err(),
        Denied::IsAllowedRoot
    );
    assert!(f
        .check(&f.env.windir.join(r"Temp\w.tmp"), cat(&scope))
        .is_ok());
}

#[test]
fn denies_folder_that_contains_allowed_roots() {
    let f = Fixture::new();
    assert_denied(f.check(&f.profile("AppData"), cat(&[])), |e| {
        matches!(e, Denied::ContainsProtected(_))
    });
}

// --- Protected folders ------------------------------------------------------------------------

#[test]
fn denies_documents_in_category_context() {
    let f = Fixture::new();
    assert_denied(
        f.check(&f.profile(r"Documents\report.docx"), cat(&[])),
        |e| matches!(e, Denied::Protected(_)),
    );
}

#[test]
fn denies_desktop_in_category_context() {
    let f = Fixture::new();
    assert_denied(f.check(&f.profile(r"Desktop\note.txt"), cat(&[])), |e| {
        matches!(e, Denied::Protected(_))
    });
}

#[test]
fn denies_onedrive_in_category_context() {
    let f = Fixture::new();
    assert_denied(
        f.check(&f.profile(r"OneDrive - Personal\photo.jpg"), cat(&[])),
        |e| matches!(e, Denied::Protected(_)),
    );
}

#[test]
fn allows_large_file_inside_documents() {
    let f = Fixture::new();
    assert!(f
        .check(
            &f.profile(r"Documents\report.docx"),
            DeleteContext::LargeFile
        )
        .is_ok());
}

#[test]
fn allows_duplicate_inside_onedrive() {
    let f = Fixture::new();
    assert!(f
        .check(
            &f.profile(r"OneDrive - Personal\photo.jpg"),
            DeleteContext::Duplicate
        )
        .is_ok());
}

#[test]
fn allows_duplicates_in_downloads_and_desktop() {
    let f = Fixture::new();
    for rel in [r"Downloads\big.iso", r"Desktop\note.txt"] {
        assert!(
            f.check(&f.profile(rel), DeleteContext::Duplicate).is_ok(),
            "{rel}"
        );
    }
}

#[test]
fn duplicate_context_refuses_folders() {
    let f = Fixture::new();
    assert!(f
        .check(&f.profile(r"Documents\app"), DeleteContext::Duplicate)
        .is_err());
}

#[test]
fn large_file_context_refuses_folders() {
    let f = Fixture::new();
    assert_denied(
        f.check(&f.profile("Downloads"), DeleteContext::LargeFile),
        |e| matches!(e, Denied::WrongKind(_)),
    );
}

#[test]
fn allows_node_modules_inside_documents() {
    let f = Fixture::new();
    assert!(f
        .check(
            &f.profile(r"Documents\app\node_modules"),
            DeleteContext::NodeModules
        )
        .is_ok());
}

#[test]
fn node_modules_context_requires_exact_name() {
    let f = Fixture::new();
    assert_denied(
        f.check(
            &f.profile(r"AppData\Local\Temp\node_modules2"),
            DeleteContext::NodeModules,
        ),
        |e| matches!(e, Denied::WrongKind(_)),
    );
    assert_denied(
        f.check(&f.profile(r"Documents\app"), DeleteContext::NodeModules),
        |e| matches!(e, Denied::WrongKind(_)),
    );
}

#[test]
fn node_modules_exception_does_not_reach_secrets() {
    let f = Fixture::new();
    assert_denied(
        f.check(&f.profile(r".ssh\node_modules"), DeleteContext::NodeModules),
        |e| matches!(e, Denied::Protected(_)),
    );
}

#[test]
fn denies_ssh_keys_in_every_context() {
    let f = Fixture::new();
    let key = f.profile(r".ssh\id_ed25519");
    for ctx in [DeleteContext::LargeFile, DeleteContext::Duplicate, cat(&[])] {
        assert_denied(f.check(&key, ctx), |e| matches!(e, Denied::Protected(_)));
    }
}

#[test]
fn denies_aws_credentials() {
    let f = Fixture::new();
    assert_denied(
        f.check(&f.profile(r".aws\credentials"), DeleteContext::LargeFile),
        |e| matches!(e, Denied::Protected(_)),
    );
}

#[test]
fn denies_windows_credentials_and_protect() {
    let f = Fixture::new();
    for rel in [
        r"AppData\Roaming\Microsoft\Credentials\blob",
        r"AppData\Roaming\Microsoft\Protect\key",
    ] {
        assert_denied(f.check(&f.profile(rel), DeleteContext::LargeFile), |e| {
            matches!(e, Denied::Protected(_))
        });
    }
}

#[test]
fn denies_the_former_own_app_folders_too() {
    let f = Fixture::new();
    for rel in [
        r"AppData\Local\LimpaWin\history.jsonl",
        r"AppData\Roaming\LimpaWin\settings.json",
        r"AppData\Roaming\Purgo\settings.json",
    ] {
        assert_eq!(
            f.check(&f.profile(rel), DeleteContext::LargeFile)
                .unwrap_err(),
            Denied::OwnAppFolder,
            "{rel}"
        );
    }
}

#[test]
fn denies_own_app_folder() {
    let f = Fixture::new();
    assert_eq!(
        f.check(
            &f.profile(r"AppData\Local\Purgo\settings.json"),
            DeleteContext::LargeFile
        )
        .unwrap_err(),
        Denied::OwnAppFolder
    );
}

#[test]
fn denies_other_users() {
    let f = Fixture::new();
    let other = f.tmp.path().join(r"Users\other\AppData\Local\Temp\x.tmp");
    assert_eq!(
        f.check(&other, DeleteContext::LargeFile).unwrap_err(),
        Denied::OtherUser
    );
    let public = f.tmp.path().join(r"Users\Public\shared.txt");
    assert_eq!(
        f.check(&public, DeleteContext::LargeFile).unwrap_err(),
        Denied::OtherUser
    );
}

#[test]
fn denies_recycle_bin_folder() {
    let f = Fixture::new();
    let p = f.env.temp.join(r"$Recycle.Bin\S-1-5\file");
    assert_eq!(
        f.check(&p, DeleteContext::LargeFile).unwrap_err(),
        Denied::RecycleBinFolder
    );
}

// --- Browser profiles -------------------------------------------------------------------------

#[test]
fn allows_browser_cache_through_its_category() {
    let f = Fixture::new();
    let cache = f.profile(r"AppData\Local\Google\Chrome\User Data\Default\Cache\data_0");
    assert!(f.in_category("chrome", &cache).is_ok());
}

#[test]
fn denies_browser_cookies_even_through_its_category() {
    let f = Fixture::new();
    let cookies = f.profile(r"AppData\Local\Google\Chrome\User Data\Default\Cookies");
    assert_eq!(
        f.in_category("chrome", &cookies).unwrap_err(),
        Denied::BrowserProfile
    );
}

#[test]
fn denies_browser_files_outside_category_context() {
    let f = Fixture::new();
    let cache = f.profile(r"AppData\Local\Google\Chrome\User Data\Default\Cache\data_0");
    assert_eq!(
        f.check(&cache, DeleteContext::LargeFile).unwrap_err(),
        Denied::BrowserProfile
    );
}

// --- Category scope ---------------------------------------------------------------------------

#[test]
fn allows_cache_entry_inside_category_scope() {
    let f = Fixture::new();
    let entry = f.profile(r"AppData\Local\npm-cache\_cacache\index-v5");
    assert!(f.in_category("npm", &entry).is_ok());
}

#[test]
fn denies_category_folder_itself_in_contents_mode() {
    let f = Fixture::new();
    let folder = f.profile(r"AppData\Local\npm-cache\_cacache");
    assert_eq!(
        f.in_category("npm", &folder).unwrap_err(),
        Denied::OutsideCategory
    );
}

#[test]
fn denies_path_outside_category_scope() {
    let f = Fixture::new();
    let other = f.profile(r"AppData\Local\Temp\old.tmp");
    assert_eq!(
        f.in_category("npm", &other).unwrap_err(),
        Denied::OutsideCategory
    );
}

#[test]
fn files_mode_only_accepts_matched_files() {
    let f = Fixture::new();
    let explorer = r"AppData\Local\Microsoft\Windows\Explorer";
    assert!(f
        .in_category(
            "thumbcache",
            &f.profile(&format!(r"{explorer}\thumbcache_256.db"))
        )
        .is_ok());
    assert_eq!(
        f.in_category(
            "thumbcache",
            &f.profile(&format!(r"{explorer}\iconcache_256.db"))
        )
        .unwrap_err(),
        Denied::OutsideCategory
    );
}

// --- Path shape and links ---------------------------------------------------------------------

#[test]
fn denies_junction_pointing_to_documents() {
    let f = Fixture::new();
    let link = f.env.temp.join("innocent");
    make_junction(&link, &f.profile("Documents"));
    let scope = f.scope("user-temp");
    assert_denied(f.check(&link, cat(&scope)), |e| {
        matches!(e, Denied::ReparsePoint(_))
    });
    assert_denied(f.check(&link.join("report.docx"), cat(&scope)), |e| {
        matches!(e, Denied::ReparsePoint(_))
    });
}

#[test]
fn denies_symlink() {
    let f = Fixture::new();
    let link = f.env.temp.join("sym");
    if !try_make_dir_symlink(&link, &f.profile("Documents")) {
        return;
    }
    let scope = f.scope("user-temp");
    assert_denied(f.check(&link, cat(&scope)), |e| {
        matches!(e, Denied::ReparsePoint(_))
    });
}

#[test]
fn denies_parent_dir_components() {
    let f = Fixture::new();
    let sneaky = f.env.temp.join(r"..\..\..\Documents\report.docx");
    assert_eq!(
        f.check(&sneaky, DeleteContext::LargeFile).unwrap_err(),
        Denied::NotAbsoluteOrRelativeParts
    );
}

#[test]
fn denies_relative_paths() {
    let f = Fixture::new();
    assert_eq!(
        f.check(
            Path::new(r"Documents\report.docx"),
            DeleteContext::LargeFile
        )
        .unwrap_err(),
        Denied::NotAbsoluteOrRelativeParts
    );
}

#[test]
fn denies_unc_and_device_paths() {
    let f = Fixture::new();
    for p in [
        r"\\server\share\cache\x",
        r"\\?\UNC\server\share\x",
        r"\\.\C:\Users\x",
    ] {
        assert_eq!(
            f.check(Path::new(p), DeleteContext::LargeFile).unwrap_err(),
            Denied::Unc,
            "{p}"
        );
    }
}

#[test]
fn denies_missing_paths() {
    let f = Fixture::new();
    assert_eq!(
        f.check(&f.env.temp.join("ghost.tmp"), cat(&[]))
            .unwrap_err(),
        Denied::NotFound
    );
}

#[test]
fn returns_canonical_path_regardless_of_casing() {
    let f = Fixture::new();
    let lower = PathBuf::from(
        f.profile(r"Documents\report.docx")
            .to_string_lossy()
            .to_lowercase(),
    );
    let authorized = f.check(&lower, DeleteContext::LargeFile).unwrap();
    assert!(authorized.ends_with(r"Documents\report.docx"));
}

#[test]
fn user_temp_category_accepts_old_files() {
    let f = Fixture::new();
    assert!(f
        .in_category("user-temp", &f.env.temp.join("old.tmp"))
        .is_ok());
}

// --- Deletion primitives ----------------------------------------------------------------------

#[test]
fn deleting_a_folder_does_not_follow_junctions_inside_it() {
    let f = Fixture::new();
    let victim = f.env.temp.join("victim");
    write_file(&victim.join("junk.tmp"), 16);
    make_junction(&victim.join("docs"), &f.profile("Documents"));

    let scope = f.scope("user-temp");
    let item = f.auth.authorize(&victim, &cat(&scope)).unwrap();
    delete_permanently(&item).unwrap();

    assert!(!victim.exists());
    assert!(f.profile(r"Documents\report.docx").exists());
}

#[test]
fn authorized_item_swapped_for_a_junction_is_not_deleted() {
    let f = Fixture::new();
    let target = f.env.temp.join("swap");
    fs::create_dir_all(&target).unwrap();
    let scope = f.scope("user-temp");
    let item = f.auth.authorize(&target, &cat(&scope)).unwrap();

    fs::remove_dir(&target).unwrap();
    make_junction(&target, &f.profile("Documents"));

    assert!(delete_permanently(&item).is_err());
    assert!(f.profile(r"Documents\report.docx").exists());
}

#[test]
fn delete_tree_reports_only_the_files_it_removed() {
    use std::sync::atomic::{AtomicU64, Ordering};

    let f = Fixture::new();
    let victim = f.env.temp.join("tree");
    write_file(&victim.join("a.tmp"), 10);
    write_file(&victim.join(r"sub\b.tmp"), 20);
    write_file(&victim.join(r"sub\keep.log"), 40);
    let scope = f.scope("user-temp");
    let item = f.auth.authorize(&victim, &cat(&scope)).unwrap();

    let bytes = AtomicU64::new(0);
    let files = AtomicU64::new(0);
    let keep = |path: &Path, _: &fs::Metadata| path.extension().is_some_and(|e| e == "log");
    let outcome = purgo_lib::safety::delete_tree(
        &item,
        true,
        &keep,
        &purgo_lib::cancel::CancelToken::new(),
        &|b, n| {
            bytes.fetch_add(b, Ordering::Relaxed);
            files.fetch_add(n, Ordering::Relaxed);
        },
    );

    assert_eq!(bytes.load(Ordering::Relaxed), 30);
    assert_eq!(files.load(Ordering::Relaxed), 2);
    assert_eq!(
        (outcome.freed_bytes, outcome.deleted_files, outcome.kept),
        (30, 2, 1)
    );
    assert!(victim.join(r"sub\keep.log").exists());
}
