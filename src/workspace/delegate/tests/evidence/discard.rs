use super::*;
use crate::assistant_tasks::evidence::saved::Proof;
use crate::workspace::delegate::evidence::{decide, record_review};

#[gpui_kit::test]
fn declining_after_a_conflict_retires_the_approval_and_preserves_both_folders(cx: &mut TestAppContext) {
    let (world, _file) = lab(cx, "decline-return");
    if repo(&world).is_none() { return println!("SKIPPED: git is not here"); }
    let op = begin_edit(cx, &world, "Check the parser");
    let tree = tree_of(&world, &op);
    change_line(&tree, "src/lib.rs", 3, "worker");
    edit_session(cx, &world, CHILD, &op);
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.delegate_ended_for_test(&op, "Finished", window, cx));
    for _ in 0..8 { settle(cx, world.handle); }
    assert!(record_review(&world.stores, &task_of(&world, &op), true));
    let approved = task_of(&world, &op);
    change_line(&world.root, "src/lib.rs", 3, "local");
    let read = |dir: &Path| std::fs::read(dir.join("src/lib.rs")).unwrap();
    let both = (read(&world.root), read(&tree));
    assert!(!decide(&world.stores, &approved, None, Some("obsolete")));
    assert!(record_review(&world.stores, &approved, false));
    let declined = task_of(&world, &op);
    assert_eq!(Proof::read(&declined).unwrap().reviewed(&declined), Some(false));
    assert!(!record_review(&world.stores, &approved, true));
    assert_eq!((read(&world.root), read(&tree)), both);
}
