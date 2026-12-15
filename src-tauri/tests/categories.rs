mod common;

use std::path::Path;

use common::write_file;
use purgo_lib::categories::expand::EnvVars;
use purgo_lib::categories::{Catalog, CleanMode, Group, Risk, ScanLevel};
use tempfile::TempDir;

#[test]
fn embedded_catalog_is_valid_and_complete() {
    let catalog = Catalog::embedded();
    assert!(
        catalog.errors.is_empty(),
        "catalog errors: {:#?}",
        catalog.errors
    );
    assert_eq!(catalog.categories.len(), 27);

    let count = |g: Group| catalog.categories.iter().filter(|c| c.group == g).count();
    assert_eq!(count(Group::System), 9);
    assert_eq!(count(Group::Dev), 10);
    assert_eq!(count(Group::Apps), 4);
    assert_eq!(count(Group::Browsers), 4);
}

#[test]
fn review_first_categories_are_unchecked() {
    let catalog = Catalog::embedded();
    for id in [
        "nuget",
        "gradle",
        "dot-cache",
        "thumbcache",
        "recycle-bin",
        "docker",
    ] {
        assert!(!catalog.get(id).unwrap().default_checked, "{id}");
    }
}

#[test]
fn browser_categories_only_target_cache_folders() {
    let catalog = Catalog::embedded();
    let env = EnvVars::fake(Path::new(r"C:\fake"));
    for category in catalog
        .categories
        .iter()
        .filter(|c| c.group == Group::Browsers)
    {
        for pattern in &category.patterns {
            let shown = pattern.display(&env).to_lowercase();
            assert!(shown.contains("cache"), "{}: {shown}", category.id);
            for forbidden in ["cookies", "login data", "history"] {
                assert!(!shown.contains(forbidden), "{}: {shown}", category.id);
            }
        }
    }
}

/// Snapshot of every pattern after variable and brace expansion, with a fake profile.
#[test]
fn path_expansion_snapshot() {
    let catalog = Catalog::embedded();
    let env = EnvVars::fake(Path::new(r"C:\fake"));
    let mut out = String::new();
    for category in &catalog.categories {
        out.push_str(&format!("{} ({:?})\n", category.id, category.mode));
        for pattern in &category.patterns {
            out.push_str(&format!("  {}\n", pattern.display(&env)));
        }
    }
    insta::assert_snapshot!(out);
}

#[test]
fn resolves_globs_and_braces_against_a_fake_profile() {
    let tmp = TempDir::new().unwrap();
    let env = EnvVars::fake(tmp.path());
    let chrome = env.local_app_data.join(r"Google\Chrome\User Data");
    write_file(&chrome.join(r"Default\Cache\f"), 1);
    write_file(&chrome.join(r"Profile 2\Code Cache\f"), 1);
    write_file(&chrome.join(r"Profile 2\Cookies"), 1);
    write_file(&chrome.join(r"System Profile\Cache\f"), 1);
    let explorer = env.local_app_data.join(r"Microsoft\Windows\Explorer");
    write_file(&explorer.join("thumbcache_256.db"), 1);
    write_file(&explorer.join("iconcache_256.db"), 1);

    let catalog = Catalog::embedded();
    let rel = |id: &str| -> Vec<String> {
        catalog
            .get(id)
            .unwrap()
            .resolve_paths(&env)
            .iter()
            .map(|p| {
                p.strip_prefix(tmp.path())
                    .unwrap()
                    .display()
                    .to_string()
                    .replace('\\', "/")
            })
            .collect()
    };

    assert_eq!(
        rel("chrome"),
        [
            "Users/me/AppData/Local/Google/Chrome/User Data/Default/Cache",
            "Users/me/AppData/Local/Google/Chrome/User Data/Profile 2/Code Cache",
        ]
    );
    assert_eq!(
        rel("thumbcache"),
        ["Users/me/AppData/Local/Microsoft/Windows/Explorer/thumbcache_256.db"]
    );
    assert!(rel("firefox").is_empty());
}

#[test]
fn glob_does_not_step_through_junctions() {
    let tmp = TempDir::new().unwrap();
    let env = EnvVars::fake(tmp.path());
    let outside = tmp.path().join("outside");
    write_file(&outside.join(r"cache2\f"), 1);
    let profiles = env.local_app_data.join(r"Mozilla\Firefox\Profiles");
    std::fs::create_dir_all(&profiles).unwrap();
    common::make_junction(&profiles.join("evil.default"), &outside);

    let catalog = Catalog::embedded();
    assert!(catalog
        .get("firefox")
        .unwrap()
        .resolve_paths(&env)
        .is_empty());
}

#[test]
fn invalid_entries_are_reported_and_skipped() {
    let json = r#"{
        "version": 1,
        "categories": [
            { "id": "ok", "group": "dev", "nameKey": "category.ok.name", "paths": ["%TEMP%\\x"],
              "mode": "contents", "defaultChecked": true, "requiresAdmin": false, "autoSafe": true, "risk": "safe" },
            { "id": "abs", "group": "dev", "nameKey": "category.abs.name", "paths": ["C:\\Windows"],
              "mode": "contents", "defaultChecked": true, "requiresAdmin": false, "autoSafe": false, "risk": "safe" },
            { "id": "up", "group": "dev", "nameKey": "category.up.name", "paths": ["%TEMP%\\..\\.."],
              "mode": "contents", "defaultChecked": true, "requiresAdmin": false, "autoSafe": false, "risk": "safe" },
            { "id": "typo", "group": "dev", "nameKey": "category.typo.name", "pathz": [],
              "mode": "contents", "defaultChecked": true, "requiresAdmin": false, "autoSafe": false, "risk": "safe" },
            { "id": "ok", "group": "dev", "nameKey": "category.ok.name", "paths": ["%TEMP%\\y"],
              "mode": "contents", "defaultChecked": true, "requiresAdmin": false, "autoSafe": true, "risk": "safe" },
            { "id": "cmd", "group": "dev", "nameKey": "category.cmd.name", "mode": "command",
              "defaultChecked": false, "requiresAdmin": false, "autoSafe": false, "risk": "advanced" }
        ]
    }"#;
    let catalog = Catalog::from_json(json);
    let ids: Vec<_> = catalog.categories.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["ok"]);
    let failed: Vec<_> = catalog.errors.iter().map(|e| e.entry.as_str()).collect();
    assert_eq!(failed, ["abs", "up", "typo", "ok", "cmd"]);
}

fn entry(extra: &str) -> String {
    format!(
        r#"{{ "version": 1, "categories": [ {{ "id": "x", "group": "dev",
            "nameKey": "category.x.name", "paths": ["%TEMP%\\x"], "mode": "contents",
            "defaultChecked": true, {extra} }} ] }}"#
    )
}

#[test]
fn every_embedded_category_has_a_consistent_risk() {
    let catalog = Catalog::embedded();
    assert!(catalog.errors.is_empty(), "{:?}", catalog.errors);
    for c in &catalog.categories {
        if c.requires_admin || c.mode == CleanMode::Command {
            assert_eq!(c.risk, Risk::Advanced, "{}", c.id);
        }
        if c.auto_safe {
            assert_eq!(c.risk, Risk::Safe, "{}", c.id);
        }
    }
    assert_eq!(catalog.get("user-temp").unwrap().risk, Risk::Safe);
    assert_eq!(catalog.get("nuget").unwrap().risk, Risk::Caution);
    assert_eq!(catalog.get("windows-update").unwrap().risk, Risk::Advanced);
}

/// Cleaning shader caches makes games stutter while shaders compile again (ADR 0010).
#[test]
fn shader_cache_is_caution_and_never_auto_cleaned() {
    let catalog = Catalog::embedded();
    let shader = catalog.get("shader-cache").unwrap();
    assert_eq!(shader.risk, Risk::Caution);
    assert!(!shader.auto_safe);
    assert!(!shader.default_checked);
    assert!(shader.note_key.is_some());
}

#[test]
fn risk_is_required_and_checked_against_other_fields() {
    let ok = Catalog::from_json(&entry(
        r#""requiresAdmin": false, "autoSafe": false, "risk": "caution""#,
    ));
    assert!(ok.errors.is_empty(), "{:?}", ok.errors);

    for extra in [
        r#""requiresAdmin": false, "autoSafe": false"#,
        r#""requiresAdmin": false, "autoSafe": false, "risk": "bogus""#,
        r#""requiresAdmin": true, "autoSafe": false, "risk": "caution""#,
        r#""requiresAdmin": false, "autoSafe": true, "risk": "caution""#,
    ] {
        let catalog = Catalog::from_json(&entry(extra));
        assert!(catalog.categories.is_empty(), "{extra}");
        assert_eq!(catalog.errors.len(), 1, "{extra}");
    }
}

#[test]
fn scan_levels_include_the_expected_risks() {
    assert!(ScanLevel::Simple.includes(Risk::Safe));
    assert!(!ScanLevel::Simple.includes(Risk::Caution));
    assert!(ScanLevel::Medium.includes(Risk::Caution));
    assert!(!ScanLevel::Medium.includes(Risk::Advanced));
    assert!(ScanLevel::Complete.includes(Risk::Advanced));
}

#[test]
fn malformed_json_gives_a_clear_error() {
    let catalog = Catalog::from_json("{ not json");
    assert!(catalog.categories.is_empty());
    assert_eq!(catalog.errors.len(), 1);
    assert_eq!(catalog.errors[0].entry, "catalog");
}

#[test]
fn recycle_bin_and_docker_have_no_paths() {
    let catalog = Catalog::embedded();
    assert_eq!(
        catalog.get("recycle-bin").unwrap().mode,
        CleanMode::RecycleBin
    );
    assert!(catalog.get("docker").unwrap().patterns.is_empty());
}
