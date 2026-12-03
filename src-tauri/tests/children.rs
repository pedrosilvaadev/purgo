mod common;

use common::{make_junction, write_file};
use purgo_lib::cancel::CancelToken;
use purgo_lib::categories::expand::EnvVars;
use purgo_lib::categories::Catalog;
use purgo_lib::safety::{Authorizer, SafetyRoots};
use purgo_lib::scanner::children::{list_category_children, ChildrenError, MAX_CHILDREN};
use tempfile::TempDir;

struct Fixture {
    _tmp: TempDir,
    env: EnvVars,
    catalog: Catalog,
    auth: Authorizer,
}

impl Fixture {
    fn new() -> Self {
        let tmp = TempDir::new().unwrap();
        let env = EnvVars::fake(tmp.path());
        write_file(
            &env.local_app_data.join(r"npm-cache\_cacache\index\a"),
            1_000,
        );
        write_file(&env.local_app_data.join(r"npm-cache\_cacache\index\b"), 24);
        write_file(
            &env.local_app_data.join(r"npm-cache\_cacache\content\c"),
            500,
        );
        write_file(&env.local_app_data.join(r"npm-cache\_cacache\tmp.bin"), 7);
        write_file(&env.user_profile.join(r"Documents\keep.txt"), 9);
        let auth = Authorizer::new(SafetyRoots::from_env(&env));
        Self {
            _tmp: tmp,
            env,
            catalog: Catalog::embedded(),
            auth,
        }
    }

    fn list(
        &self,
        id: &str,
    ) -> Result<purgo_lib::scanner::children::CategoryChildren, ChildrenError> {
        list_category_children(
            self.catalog.get(id).unwrap(),
            &self.env,
            &self.auth,
            &CancelToken::new(),
        )
    }
}

#[test]
fn lists_children_with_sizes_largest_first() {
    let f = Fixture::new();
    let children = f.list("npm").unwrap();
    let rows: Vec<_> = children
        .entries
        .iter()
        .map(|e| (e.name.as_str(), e.bytes, e.files, e.is_dir))
        .collect();
    assert_eq!(
        rows,
        vec![
            ("index", 1_024, 2, true),
            ("content", 500, 1, true),
            ("tmp.bin", 7, 1, false),
        ]
    );
    assert_eq!(children.others_count, 0);
    assert!(children.entries.iter().all(|e| e.modified_ms.is_some()));
    assert!(children.entries[0].path.ends_with("index"));
}

#[test]
fn denied_and_junction_entries_are_hidden() {
    let f = Fixture::new();
    make_junction(
        &f.env.local_app_data.join(r"npm-cache\_cacache\evil"),
        &f.env.user_profile.join("Documents"),
    );
    let children = f.list("npm").unwrap();
    assert_eq!(children.entries.len(), 3);
    assert!(children.entries.iter().all(|e| e.name != "evil"));
}

#[test]
fn categories_that_are_not_contents_mode_are_rejected() {
    let f = Fixture::new();
    for id in ["thumbcache", "recycle-bin", "docker"] {
        assert!(
            matches!(f.list(id), Err(ChildrenError::NotExpandable(_))),
            "{id}"
        );
    }
}

#[test]
fn long_lists_are_capped_and_summed_into_others() {
    let f = Fixture::new();
    let dir = f.env.local_app_data.join(r"npm-cache\_cacache");
    for i in 0..(MAX_CHILDREN + 5) {
        write_file(&dir.join(format!("many-{i:04}")), 2);
    }
    let children = f.list("npm").unwrap();
    assert_eq!(children.entries.len(), MAX_CHILDREN);
    // 3 original + 505 small ones = 508 rows; the 8 smallest are folded into "others".
    assert_eq!(children.others_count, 8);
    assert_eq!(children.others_bytes, 16);
    // Largest stay on top.
    assert_eq!(children.entries[0].name, "index");
}

#[test]
fn cancelled_listing_stops() {
    let f = Fixture::new();
    let cancel = CancelToken::new();
    cancel.cancel();
    let result = list_category_children(f.catalog.get("npm").unwrap(), &f.env, &f.auth, &cancel);
    assert!(matches!(result, Err(ChildrenError::Cancelled)));
}
