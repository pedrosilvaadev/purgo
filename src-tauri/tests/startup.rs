use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use limpawin_lib::startup::{
    approved_is_enabled, approved_value, executable_of, list_items, parse_tasks_xml, set_enabled,
    RawEntry, StartupItem, StartupSource, StartupSystem, ToggleError, WindowsStartup,
};

#[derive(Default)]
struct Fake {
    entries: HashMap<StartupSource, Vec<RawEntry>>,
    approved: RefCell<HashMap<(StartupSource, String), Vec<u8>>>,
    files: HashSet<PathBuf>,
    writes: RefCell<u32>,
}

impl Fake {
    fn with(mut self, source: StartupSource, name: &str, command: &str) -> Self {
        self.entries.entry(source).or_default().push(RawEntry {
            name: name.into(),
            command: command.into(),
            enabled: None,
        });
        self
    }
    fn file(mut self, path: &str) -> Self {
        self.files.insert(PathBuf::from(path));
        self
    }
}

impl StartupSystem for Fake {
    fn entries(&self, source: StartupSource) -> Vec<RawEntry> {
        self.entries.get(&source).cloned().unwrap_or_default()
    }
    fn approved(&self, source: StartupSource, name: &str) -> Option<Vec<u8>> {
        self.approved
            .borrow()
            .get(&(source, name.to_string()))
            .cloned()
    }
    fn set_approved(&self, source: StartupSource, name: &str, value: &[u8]) -> Result<(), String> {
        *self.writes.borrow_mut() += 1;
        self.approved
            .borrow_mut()
            .insert((source, name.to_string()), value.to_vec());
        Ok(())
    }
    fn env(&self, name: &str) -> Option<String> {
        (name.eq_ignore_ascii_case("ProgramFiles")).then(|| r"C:\Program Files".to_string())
    }
    fn exists(&self, path: &Path) -> bool {
        self.files.contains(path)
    }
}

fn find<'a>(items: &'a [StartupItem], name: &str) -> &'a StartupItem {
    items.iter().find(|i| i.name == name).unwrap()
}

fn sample() -> Fake {
    Fake::default()
        .with(
            StartupSource::RunUser,
            "Spotify",
            r#""C:\Apps\Spotify.exe" --minimized"#,
        )
        .with(
            StartupSource::RunUser,
            "Gone",
            r"C:\Old\gone.exe /background",
        )
        .with(
            StartupSource::RunMachine,
            "Vendor",
            r"%ProgramFiles%\Vendor\tray.exe",
        )
        .with(
            StartupSource::FolderUser,
            "Notes.lnk",
            r"C:\Users\me\Startup\Notes.lnk",
        )
        .file(r"C:\Apps\Spotify.exe")
        .file(r"C:\Program Files\Vendor\tray.exe")
}

#[test]
fn lists_items_with_state_orphans_and_permissions() {
    let fake = sample();
    fake.approved.borrow_mut().insert(
        (StartupSource::RunUser, "Spotify".into()),
        vec![3, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8],
    );
    let items = list_items(&fake, false);
    assert_eq!(items.len(), 4);

    let spotify = find(&items, "Spotify");
    assert_eq!(spotify.id, "run-user:Spotify");
    assert!(!spotify.enabled && !spotify.orphan && spotify.can_toggle);

    let gone = find(&items, "Gone");
    assert!(gone.enabled && gone.orphan);

    // Machine-wide: expanded %ProgramFiles% exists; read-only without admin.
    let vendor = find(&items, "Vendor");
    assert!(vendor.enabled && !vendor.orphan && !vendor.can_toggle);
    assert!(list_items(&fake, true)
        .iter()
        .any(|i| i.name == "Vendor" && i.can_toggle));

    // Shortcuts are never judged orphans: their target is not resolved.
    assert!(!find(&items, "Notes.lnk").orphan);
}

#[test]
fn toggling_writes_only_the_startup_approved_value() {
    let fake = sample();
    set_enabled(&fake, false, "run-user:Spotify", false, true).unwrap();
    let value = fake
        .approved
        .borrow()
        .get(&(StartupSource::RunUser, "Spotify".to_string()))
        .cloned()
        .unwrap();
    assert_eq!((value.len(), value[0]), (12, 3));
    assert!(!find(&list_items(&fake, false), "Spotify").enabled);
    // The entry itself is untouched.
    assert_eq!(fake.entries(StartupSource::RunUser).len(), 2);

    set_enabled(&fake, false, "run-user:Spotify", true, true).unwrap();
    assert!(find(&list_items(&fake, false), "Spotify").enabled);
}

#[test]
fn refuses_unknown_read_only_and_writes_nothing_in_simulation() {
    let fake = sample().with(StartupSource::Task, r"\Updater", r"C:\Apps\upd.exe");
    assert_eq!(
        set_enabled(&fake, false, "run-user:Nope", false, true),
        Err(ToggleError::Unknown("run-user:Nope".into()))
    );
    assert!(matches!(
        set_enabled(&fake, false, "run-machine:Vendor", false, true),
        Err(ToggleError::ReadOnly(_))
    ));
    // Tasks stay read-only even as administrator (ADR 0005).
    assert!(matches!(
        set_enabled(&fake, true, r"task:\Updater", false, true),
        Err(ToggleError::ReadOnly(_))
    ));
    set_enabled(&fake, false, "run-user:Spotify", false, false).unwrap();
    assert_eq!(*fake.writes.borrow(), 0);
}

#[test]
fn reads_and_builds_startup_approved_values() {
    assert!(approved_is_enabled(&[2, 0, 0, 0]));
    assert!(approved_is_enabled(&[6, 0, 0, 0]));
    assert!(!approved_is_enabled(&[3, 0, 0, 0]));
    assert!(!approved_is_enabled(&[7]));
    assert!(approved_is_enabled(&[]));

    let now = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    assert_eq!(
        approved_value(true, now),
        [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
    );
    let off = approved_value(false, now);
    assert_eq!(off[0], 3);
    let ticks = u64::from_le_bytes(off[4..].try_into().unwrap());
    assert_eq!(ticks, 116_444_736_000_000_000 + 1_700_000_000 * 10_000_000);
}

#[test]
fn finds_the_executable_of_a_command_line() {
    let env = |name: &str| (name == "SystemRoot").then(|| r"C:\Windows".to_string());
    let cases = [
        (
            r#""C:\Program Files\App\app.exe" -silent"#,
            Some(r"C:\Program Files\App\app.exe"),
        ),
        (
            r"C:\Program Files\App\app.exe -silent",
            Some(r"C:\Program Files\App\app.exe"),
        ),
        (
            r"%SystemRoot%\system32\cmd.exe /c x",
            Some(r"C:\Windows\system32\cmd.exe"),
        ),
        (r"C:\tools\run.bat now", Some(r"C:\tools\run.bat")),
        ("rundll32.exe shell32.dll,Control_RunDLL", None),
        (r"%Unknown%\x.exe", None),
        (r"\\server\share\x.exe", None),
    ];
    for (command, expected) in cases {
        assert_eq!(
            executable_of(command, env),
            expected.map(PathBuf::from),
            "{command}"
        );
    }
}

#[test]
fn parses_logon_tasks_and_skips_windows_own() {
    let xml = r#"
<Tasks>
<!-- \Vendor Updater -->
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Triggers><LogonTrigger><Enabled>true</Enabled></LogonTrigger></Triggers>
  <Settings><Enabled>false</Enabled></Settings>
  <Actions><Exec><Command>C:\Program Files\Vendor\upd.exe</Command><Arguments>/logon</Arguments></Exec></Actions>
</Task>
<!-- \Nightly -->
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Triggers><CalendarTrigger/></Triggers>
  <Actions><Exec><Command>C:\x.exe</Command></Exec></Actions>
</Task>
<!-- \Microsoft\Windows\Something -->
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Triggers><LogonTrigger/></Triggers>
  <Actions><Exec><Command>C:\Windows\y.exe</Command></Exec></Actions>
</Task>
<!-- \OneDrive -->
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Triggers><LogonTrigger/></Triggers>
  <Actions><Exec><Command>C:\od.exe</Command></Exec></Actions>
</Task>
</Tasks>"#;
    assert_eq!(
        parse_tasks_xml(xml),
        [
            RawEntry {
                name: r"\Vendor Updater".into(),
                command: r#""C:\Program Files\Vendor\upd.exe" /logon"#.into(),
                enabled: Some(false),
            },
            RawEntry {
                name: r"\OneDrive".into(),
                command: r"C:\od.exe".into(),
                enabled: Some(true),
            },
        ]
    );
    assert!(parse_tasks_xml("not xml").is_empty());
}

/// Reads the real machine: listing only, never toggling.
#[cfg(windows)]
#[test]
fn lists_the_real_machine_without_changing_it() {
    let items = list_items(&WindowsStartup, false);
    for item in &items {
        assert!(item.id.contains(':'));
        if item.source == StartupSource::Task {
            assert!(!item.can_toggle);
        }
    }
}
