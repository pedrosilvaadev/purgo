use purgo_lib::migration::migrate_data_folder;
use tempfile::TempDir;

#[test]
fn renames_the_old_folder_when_only_it_exists() {
    let tmp = TempDir::new().unwrap();
    let old = tmp.path().join("LimpaWin");
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(old.join("settings.json"), "{}").unwrap();

    assert!(migrate_data_folder(tmp.path()));

    assert!(!old.exists());
    assert!(tmp.path().join("Purgo").join("settings.json").is_file());
}

#[test]
fn leaves_both_folders_alone_when_the_new_one_exists() {
    let tmp = TempDir::new().unwrap();
    let old = tmp.path().join("LimpaWin");
    let new = tmp.path().join("Purgo");
    std::fs::create_dir_all(&old).unwrap();
    std::fs::create_dir_all(&new).unwrap();
    std::fs::write(old.join("a.txt"), "old").unwrap();

    assert!(!migrate_data_folder(tmp.path()));

    assert!(old.join("a.txt").is_file());
    assert!(new.is_dir());
    assert!(!new.join("a.txt").exists());
}

#[test]
fn does_nothing_when_neither_folder_exists() {
    let tmp = TempDir::new().unwrap();

    assert!(!migrate_data_folder(tmp.path()));

    assert!(!tmp.path().join("Purgo").exists());
    assert!(!tmp.path().join("LimpaWin").exists());
}
