mod common;

use common::*;
use limpawin_lib::cancel::CancelToken;
use limpawin_lib::scanner::tree::{build_tree, TreeNode};
use limpawin_lib::scanner::ScanError;
use tempfile::TempDir;

fn names(node: &TreeNode) -> Vec<Option<String>> {
    node.children.iter().map(|c| c.name.clone()).collect()
}

#[test]
fn builds_a_sized_tree_largest_first() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    write_file(&root.join(r"Videos\a.mkv"), 6_000);
    write_file(&root.join(r"Videos\b.mkv"), 2_000);
    write_file(&root.join(r"Docs\deep\x.pdf"), 1_500);
    write_file(&root.join("note.txt"), 500);

    let tree = build_tree(root, 2, &CancelToken::new()).unwrap();
    assert_eq!(tree.root.bytes, 10_000);
    assert!(tree.root.is_dir);
    assert_eq!(
        names(&tree.root),
        [
            Some("Videos".into()),
            Some("Docs".into()),
            Some("note.txt".into())
        ]
    );
    let videos = &tree.root.children[0];
    assert_eq!(videos.bytes, 8_000);
    assert_eq!(names(videos), [Some("a.mkv".into()), Some("b.mkv".into())]);

    // Depth 2 stops at Docs\deep: measured, with no children, openable later.
    let deep = &tree.root.children[1].children[0];
    assert_eq!(
        (deep.bytes, deep.children.len(), deep.has_more),
        (1_500, 0, true)
    );
}

#[test]
fn merges_children_under_half_a_percent_into_others() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    write_file(&root.join("big.bin"), 100_000);
    for i in 0..5 {
        write_file(&root.join(format!("tiny{i}.txt")), 100);
    }

    let tree = build_tree(root, 1, &CancelToken::new()).unwrap();
    assert_eq!(tree.root.children.len(), 2);
    let others = &tree.root.children[1];
    assert_eq!(
        (others.name.as_deref(), others.merged, others.bytes),
        (None, 5, 500)
    );
    assert!(others.path.is_none());
}

#[test]
fn a_single_small_child_keeps_its_name() {
    let tmp = TempDir::new().unwrap();
    write_file(&tmp.path().join("big.bin"), 100_000);
    write_file(&tmp.path().join("tiny.txt"), 10);
    let tree = build_tree(tmp.path(), 1, &CancelToken::new()).unwrap();
    assert_eq!(
        names(&tree.root),
        [Some("big.bin".into()), Some("tiny.txt".into())]
    );
}

#[cfg(windows)]
#[test]
fn does_not_follow_junctions() {
    let tmp = TempDir::new().unwrap();
    let outside = TempDir::new().unwrap();
    write_file(&outside.path().join("elsewhere.bin"), 5_000);
    write_file(&tmp.path().join("here.bin"), 10);
    make_junction(&tmp.path().join("link"), outside.path());

    let tree = build_tree(tmp.path(), 3, &CancelToken::new()).unwrap();
    assert_eq!(tree.root.bytes, 10);
    assert_eq!(names(&tree.root), [Some("here.bin".into())]);
}

#[test]
fn cancelled_build_returns_cancelled() {
    let tmp = TempDir::new().unwrap();
    write_file(&tmp.path().join("a.bin"), 10);
    let cancel = CancelToken::new();
    cancel.cancel();
    assert!(matches!(
        build_tree(tmp.path(), 2, &cancel),
        Err(ScanError::Cancelled)
    ));
}

#[test]
fn building_deletes_nothing() {
    let tmp = TempDir::new().unwrap();
    write_file(&tmp.path().join(r"a\b.bin"), 10);
    let before = snapshot_tree(tmp.path());
    build_tree(tmp.path(), 3, &CancelToken::new()).unwrap();
    assert_eq!(snapshot_tree(tmp.path()), before);
}
