//! Detects running apps that own a category (PLAN.md section 4, rule 9).

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, RefreshKind, System};

/// Names of the processes running at one moment, normalized (lower case, no `.exe`).
///
/// Take one snapshot per scan and query it for every category, instead of listing all processes
/// once per category.
#[derive(Debug, Clone, Default)]
pub struct ProcessSnapshot {
    live: Vec<String>,
}

impl ProcessSnapshot {
    pub fn capture() -> Self {
        let mut system = System::new_with_specifics(
            RefreshKind::nothing().with_processes(ProcessRefreshKind::nothing()),
        );
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing(),
        );
        Self::from_names(
            system
                .processes()
                .values()
                .map(|p| p.name().to_string_lossy().into_owned()),
        )
    }

    /// Builds a snapshot from known names, for tests.
    pub fn from_names(names: impl IntoIterator<Item = impl AsRef<str>>) -> Self {
        let mut live: Vec<String> = names.into_iter().map(|n| normalize(n.as_ref())).collect();
        live.sort();
        live.dedup();
        Self { live }
    }

    /// Returns which of `names` are running, in the order given and without duplicates.
    /// Names are compared case-insensitively and without `.exe`, so `"Code"` matches `Code.exe`.
    pub fn running(&self, names: &[impl AsRef<str>]) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for name in names {
            let name = name.as_ref();
            let wanted = normalize(name);
            let already = found.iter().any(|f| normalize(f) == wanted);
            if !already && self.live.binary_search(&wanted).is_ok() {
                found.push(name.to_string());
            }
        }
        found
    }
}

/// Returns which of `names` are running right now.
pub fn running(names: &[impl AsRef<str>]) -> Vec<String> {
    if names.is_empty() {
        return Vec::new();
    }
    ProcessSnapshot::capture().running(names)
}

fn normalize(name: &str) -> String {
    let lower = name.to_lowercase();
    lower.strip_suffix(".exe").unwrap_or(&lower).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_case_insensitively_without_extension() {
        let snapshot = ProcessSnapshot::from_names(["Code.exe", "chrome.exe"]);
        assert_eq!(
            snapshot.running(&["Code", "Cursor", "CHROME.exe"]),
            ["Code", "CHROME.exe"]
        );
    }

    #[test]
    fn deduplicates() {
        let snapshot = ProcessSnapshot::from_names(["Teams.exe"]);
        assert_eq!(snapshot.running(&["Teams", "teams.exe"]), ["Teams"]);
    }

    #[test]
    fn finds_the_current_process() {
        let exe = std::env::current_exe().unwrap();
        let me = exe.file_stem().unwrap().to_string_lossy().to_string();
        assert_eq!(
            running(&[me.clone(), "surely-not-running-xyz".into()]),
            [me]
        );
    }

    #[test]
    fn empty_input_is_empty() {
        assert!(running(&[] as &[&str]).is_empty());
    }
}
