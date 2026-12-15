//! The hooks of a person's own repository are for the commits that they make. A snapshot writes a ref in the same repository, and a `reference-transaction` that refuses a ref
//! it does not know (or one that takes a minute to look at it) is run for that ref too: a turn would have no start, and no way back, because of a hook that was never meant for it.

use super::*;
use std::os::unix::fs::PermissionsExt;

#[test]
fn a_hook_of_the_repository_that_refuses_every_ref_does_not_stop_a_snapshot_and_is_not_run_for_it() {
    let Some(p) = Project::new("hook-refuses-refs") else { return };
    p.write("a.txt", "one\n");
    p.run(&["add", "-A"]);
    p.run(&["commit", "-q", "-m", "first"]);

    let marker = p.base.join("hook-ran");
    let hook = p.dir.join(".git/hooks/reference-transaction");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    std::fs::write(&hook, format!("#!/bin/sh\ntouch '{}'\nexit 1\n", marker.display())).unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();

    p.write("a.txt", "two\n");
    let made = snapshot(&p.dir, "s", "manual");
    assert!(made.is_ok(), "a hook that the person has for their own refs does not stop a snapshot: {made:?}");
    assert!(!marker.exists(), "and it is not run for one");
}
