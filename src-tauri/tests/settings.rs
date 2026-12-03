use std::path::PathBuf;

use purgo_lib::categories::ScanLevel;
use purgo_lib::settings::{Language, ScanSchedule, Settings, SettingsStore, Theme};
use tempfile::TempDir;

#[test]
fn missing_or_corrupt_files_give_the_defaults() {
    let tmp = TempDir::new().unwrap();
    let store = SettingsStore::for_app_data(tmp.path());
    assert_eq!(store.load(), Settings::default());

    std::fs::create_dir_all(store.path().parent().unwrap()).unwrap();
    std::fs::write(store.path(), "{ not json").unwrap();
    assert_eq!(store.load(), Settings::default());
}

#[test]
fn saves_and_loads_every_field() {
    let tmp = TempDir::new().unwrap();
    let store = SettingsStore::for_app_data(tmp.path());
    let settings = Settings {
        language: Language::PtBr,
        theme: Theme::Dark,
        large_files_min_mb: 1024,
        node_modules_days: 30,
        duplicate_folders: vec![PathBuf::from(r"D:\Fotos")],
        dry_run: true,
        verbose_log: true,
        check_updates: false,
        scheduled_scan: ScanSchedule::Monthly,
        auto_clean: true,
        scan_level: ScanLevel::Complete,
    };
    store.save(&settings).unwrap();
    assert!(store.path().ends_with(r"Purgo\settings.json"));
    assert_eq!(store.load(), settings);
    // No temporary file is left behind.
    let names: Vec<_> = std::fs::read_dir(store.path().parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, ["settings.json"]);
}

#[test]
fn missing_fields_take_defaults_and_unknown_ones_are_ignored() {
    let tmp = TempDir::new().unwrap();
    let store = SettingsStore::for_app_data(tmp.path());
    std::fs::create_dir_all(store.path().parent().unwrap()).unwrap();
    std::fs::write(store.path(), r#"{ "theme": "light", "futureOption": 1 }"#).unwrap();
    assert_eq!(
        store.load(),
        Settings {
            theme: Theme::Light,
            ..Settings::default()
        }
    );
}

#[test]
fn old_file_without_scan_level_loads_as_simple() {
    let tmp = TempDir::new().unwrap();
    let store = SettingsStore::for_app_data(tmp.path());
    std::fs::create_dir_all(store.path().parent().unwrap()).unwrap();
    std::fs::write(
        store.path(),
        r#"{ "language": "en", "scheduledScan": "weekly", "autoClean": true }"#,
    )
    .unwrap();
    let loaded = store.load();
    assert_eq!(loaded.scan_level, ScanLevel::Simple);
    assert_eq!(loaded.language, Language::En);
    assert_eq!(loaded.scheduled_scan, ScanSchedule::Weekly);

    std::fs::write(store.path(), r#"{ "scanLevel": "medium" }"#).unwrap();
    assert_eq!(store.load().scan_level, ScanLevel::Medium);
}

#[test]
fn sanitize_rejects_values_the_ui_does_not_offer() {
    let settings = Settings {
        large_files_min_mb: 0,
        node_modules_days: 100_000,
        duplicate_folders: vec![
            PathBuf::from(r"D:\Fotos"),
            PathBuf::from(r"d:\fotos"),
            PathBuf::from(r"relative\path"),
            PathBuf::from(r"\\server\share"),
            PathBuf::from(r"\\?\E:\Backup"),
        ],
        ..Settings::default()
    }
    .sanitize();
    assert_eq!(settings.large_files_min_mb, 300);
    assert_eq!(settings.node_modules_days, 90);
    assert_eq!(
        settings.duplicate_folders,
        [PathBuf::from(r"D:\Fotos"), PathBuf::from(r"\\?\E:\Backup")]
    );

    let many = Settings {
        duplicate_folders: (0..30)
            .map(|i| PathBuf::from(format!(r"C:\f{i}")))
            .collect(),
        ..Settings::default()
    }
    .sanitize();
    assert_eq!(many.duplicate_folders.len(), 20);
}

#[test]
fn auto_clean_needs_a_schedule() {
    let off = Settings {
        auto_clean: true,
        ..Settings::default()
    }
    .sanitize();
    assert!(!off.auto_clean);

    let weekly = Settings {
        auto_clean: true,
        scheduled_scan: ScanSchedule::Weekly,
        ..Settings::default()
    }
    .sanitize();
    assert!(weekly.auto_clean);
}
