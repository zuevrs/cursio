//! `disk::git` looks for git in the folders named from the root only (`fix102_security_inbound`, s7).

use super::git_in;
use crate::testkit::scratch::Scratch;

#[test]
fn a_git_in_a_folder_that_is_not_named_from_the_root_is_not_the_git_that_runs() {
    let scratch = Scratch::new("disk-git-relative");
    let folder = scratch.create().to_path_buf();
    let _ = crate::testkit::stage::executable(&folder.join("git"), "#!/bin/sh\nexit 0\n");
    let near = crate::program_doors_tests::from_here(&folder);
    assert!(near.join("git").is_file(), "the way {near:?} must reach the stand-in");
    // The entries that mean "the folder I am in" (an empty one, `.`, a way from here) are no place: what is found is the real git of the
    // system, by a way from the root, or nothing on a machine that has none.
    let path = format!("{}::.:node_modules/.bin", near.display());
    let found = git_in(&path, "");
    if let Some(git) = &found {
        assert!(git.is_absolute() && !git.starts_with(&near), "{found:?}");
    }
    // Named from the root, the same folder is a place, and the first.
    assert_eq!(git_in(&folder.display().to_string(), ""), Some(folder.join("git")));
    // A home that is relative makes no place of its own either.
    let found = git_in("", "relative/home");
    if let Some(git) = &found {
        assert!(git.is_absolute(), "{found:?}");
    }
}
