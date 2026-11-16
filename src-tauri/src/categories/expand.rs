//! Path patterns used by the catalog.
//!
//! A pattern starts with a variable (`%USERPROFILE%`, `%LOCALAPPDATA%`, `%APPDATA%`, `%TEMP%` or
//! `%WINDIR%`), may contain `{a,b}` alternatives and `*` wildcards that match inside a single path
//! segment. Matching is case-insensitive, like the Windows file system.

use std::fs;
use std::path::{Path, PathBuf};

use crate::scanner::size::is_reparse_point;

/// Values of the variables a pattern can start with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvVars {
    pub user_profile: PathBuf,
    pub local_app_data: PathBuf,
    pub app_data: PathBuf,
    pub temp: PathBuf,
    pub windir: PathBuf,
}

impl EnvVars {
    /// Reads the variables of the current process. Returns `None` if one is missing.
    /// Paths are canonicalized so 8.3 short names (`C:\Users\PEDRO~1`) become long names.
    pub fn from_process() -> Option<Self> {
        let var = |name: &str| {
            let raw = PathBuf::from(std::env::var_os(name)?);
            Some(dunce::canonicalize(&raw).unwrap_or(raw))
        };
        Some(Self {
            user_profile: var("USERPROFILE")?,
            local_app_data: var("LOCALAPPDATA")?,
            app_data: var("APPDATA")?,
            temp: var("TEMP")?,
            windir: var("WINDIR").or_else(|| var("SystemRoot"))?,
        })
    }

    /// Fake profile rooted at `root`, for tests: `root\Users\me`, `...\AppData\Local`, etc.
    pub fn fake(root: &Path) -> Self {
        let profile = root.join("Users").join("me");
        Self {
            local_app_data: profile.join("AppData").join("Local"),
            app_data: profile.join("AppData").join("Roaming"),
            temp: profile.join("AppData").join("Local").join("Temp"),
            user_profile: profile,
            windir: root.join("Windows"),
        }
    }

    fn lookup(&self, name: &str) -> Option<&Path> {
        match name.to_ascii_uppercase().as_str() {
            "USERPROFILE" => Some(&self.user_profile),
            "LOCALAPPDATA" => Some(&self.local_app_data),
            "APPDATA" => Some(&self.app_data),
            "TEMP" => Some(&self.temp),
            "WINDIR" => Some(&self.windir),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PatternError {
    #[error("pattern must start with a %VARIABLE%")]
    NoLeadingVariable,
    #[error("unknown variable %{0}%")]
    UnknownVariable(String),
    #[error("unbalanced or nested braces")]
    Braces,
    #[error("'..' and '.' segments are not allowed")]
    RelativeSegment,
    #[error("empty path segment")]
    EmptySegment,
    #[error("wildcards are not allowed in the variable segment")]
    WildcardInVariable,
}

/// A pattern split into its root variable and the segments below it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    pub variable: String,
    pub segments: Vec<String>,
}

impl Pattern {
    /// Renders the pattern with `/` separators, for snapshots and logs.
    pub fn display(&self, env: &EnvVars) -> String {
        let root = env
            .lookup(&self.variable)
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        std::iter::once(root)
            .chain(self.segments.iter().cloned())
            .collect::<Vec<_>>()
            .join("\\")
    }
}

/// Validates a catalog pattern and expands its braces. Does not touch the file system.
pub fn parse(pattern: &str) -> Result<Vec<Pattern>, PatternError> {
    let rest = pattern
        .strip_prefix('%')
        .ok_or(PatternError::NoLeadingVariable)?;
    let (variable, rest) = rest
        .split_once('%')
        .ok_or(PatternError::NoLeadingVariable)?;
    if variable.contains('*') {
        return Err(PatternError::WildcardInVariable);
    }
    if EnvVars::fake(Path::new("C:\\")).lookup(variable).is_none() {
        return Err(PatternError::UnknownVariable(variable.to_string()));
    }

    let mut patterns = Vec::new();
    for expanded in expand_braces(rest)? {
        let mut segments = Vec::new();
        for segment in expanded.split(['\\', '/']).skip_while(|s| s.is_empty()) {
            match segment {
                "" => return Err(PatternError::EmptySegment),
                "." | ".." => return Err(PatternError::RelativeSegment),
                s => segments.push(s.to_string()),
            }
        }
        patterns.push(Pattern {
            variable: variable.to_ascii_uppercase(),
            segments,
        });
    }
    Ok(patterns)
}

/// Expands `{a,b}` alternatives (not nested). `x\{a,b}\{c,d}` gives four strings.
fn expand_braces(input: &str) -> Result<Vec<String>, PatternError> {
    let Some(open) = input.find('{') else {
        if input.contains('}') {
            return Err(PatternError::Braces);
        }
        return Ok(vec![input.to_string()]);
    };
    let close = input[open..]
        .find('}')
        .map(|i| i + open)
        .ok_or(PatternError::Braces)?;
    let inner = &input[open + 1..close];
    if inner.contains('{') || input[..open].contains('}') {
        return Err(PatternError::Braces);
    }
    let (prefix, suffix) = (&input[..open], &input[close + 1..]);
    let mut out = Vec::new();
    for tail in expand_braces(suffix)? {
        for alt in inner.split(',') {
            out.push(format!("{prefix}{alt}{tail}"));
        }
    }
    Ok(out)
}

/// Resolves a pattern against the file system. Returns only paths that exist, and never steps
/// through a junction, symbolic link or other reparse point below the variable root.
pub fn resolve(pattern: &Pattern, env: &EnvVars) -> Vec<PathBuf> {
    let Some(root) = env.lookup(&pattern.variable) else {
        return Vec::new();
    };
    let mut current = vec![root.to_path_buf()];
    for segment in &pattern.segments {
        let mut next = Vec::new();
        for base in &current {
            if segment.contains('*') {
                let Ok(entries) = fs::read_dir(base) else {
                    continue;
                };
                for entry in entries.flatten() {
                    let name = entry.file_name();
                    if wildcard_match(segment, &name.to_string_lossy()) {
                        push_if_plain(&mut next, entry.path());
                    }
                }
            } else {
                push_if_plain(&mut next, base.join(segment));
            }
        }
        current = next;
    }
    current.sort();
    current.dedup();
    current
}

fn push_if_plain(out: &mut Vec<PathBuf>, path: PathBuf) {
    if let Ok(meta) = fs::symlink_metadata(&path) {
        if !is_reparse_point(&meta) {
            out.push(path);
        }
    }
}

/// Case-insensitive match where `*` stands for any run of characters (within one segment).
pub fn wildcard_match(pattern: &str, name: &str) -> bool {
    let pattern: Vec<char> = pattern.to_lowercase().chars().collect();
    let name: Vec<char> = name.to_lowercase().chars().collect();
    let (mut p, mut n) = (0, 0);
    let (mut star, mut mark) = (None, 0);
    while n < name.len() {
        if p < pattern.len() && pattern[p] != '*' && pattern[p] == name[n] {
            p += 1;
            n += 1;
        } else if p < pattern.len() && pattern[p] == '*' {
            star = Some(p);
            mark = n;
            p += 1;
        } else if let Some(s) = star {
            p = s + 1;
            mark += 1;
            n = mark;
        } else {
            return false;
        }
    }
    pattern[p..].iter().all(|c| *c == '*')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wildcard() {
        assert!(wildcard_match("thumbcache_*.db", "thumbcache_256.db"));
        assert!(wildcard_match("Profile *", "profile 12"));
        assert!(wildcard_match("*", "anything"));
        assert!(!wildcard_match("Profile *", "Default"));
        assert!(!wildcard_match("thumbcache_*.db", "thumbcache_256.db.bak"));
    }

    #[test]
    fn braces() {
        let out = expand_braces(r"a\{b,c}\{d,e}").unwrap();
        assert_eq!(out, [r"a\b\d", r"a\c\d", r"a\b\e", r"a\c\e"]);
        assert_eq!(expand_braces("a{b").unwrap_err(), PatternError::Braces);
        assert_eq!(expand_braces("a{b{c}}").unwrap_err(), PatternError::Braces);
    }

    #[test]
    fn rejects_bad_patterns() {
        assert_eq!(
            parse(r"C:\Windows").unwrap_err(),
            PatternError::NoLeadingVariable
        );
        assert_eq!(
            parse(r"%HOME%\x").unwrap_err(),
            PatternError::UnknownVariable("HOME".into())
        );
        assert_eq!(
            parse(r"%TEMP%\..\x").unwrap_err(),
            PatternError::RelativeSegment
        );
        assert_eq!(
            parse(r"%TEMP%\a\\b").unwrap_err(),
            PatternError::EmptySegment
        );
    }
}
