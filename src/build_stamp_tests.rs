//! The id that `build.rs` stamps a build with (`release/stamp.rs`, which `build.rs` includes and this file includes too), asked of a repository that the test makes,
//! with a worktree beside it. A tree that nothing was changed in is its commit, in a worktree as in the checkout; what git counts as a change makes it
//! `+` and seven digits, and a file that git ignores does not; and cargo is told to watch a file that a commit in the worktree changes. The worktree is
//! the place that matters: its `.git` is a file, so `.git/HEAD`, `.git/refs` and `.git/packed-refs`, which were the files that were watched, are not
//! there, and a build that was made with changes and then committed went on saying the id of the changes (17 digits) for a tree that had none.

use crate::testkit::scratch::Scratch;
use std::path::{Path, PathBuf};
use std::process::Command;

#[path = "../release/stamp.rs"]
mod stamp;

/// Git, with the identity of the test and none of the settings of whoever runs it, asked something in `dir`: what it printed, trimmed.
fn git_in(dir: &Path, args: &[&str]) -> String {
    let mut command = Command::new("git");
    crate::testkit::git::hermetic(&mut command);
    let out = command
        .args(["-c", "user.name=Cursio", "-c", "user.email=c@example.invalid", "-c", "init.defaultBranch=main"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?} in {}: {}", dir.display(), String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// What is in the files that are watched, one entry for each (none for a folder, which has no words of its own).
fn words_of(watched: &[PathBuf]) -> Vec<Option<Vec<u8>>> {
    watched.iter().map(|path| std::fs::read(path).ok()).collect()
}

#[test]
fn a_worktree_that_nothing_was_changed_in_is_its_commit_what_git_counts_as_a_change_is_a_hash_and_a_commit_of_the_worktree_is_watched() {
    if Command::new("git").arg("--version").output().is_err() {
        println!("SKIPPED: git is not on the PATH");
        return;
    }
    let scratch = Scratch::new("build-stamp");
    let main = scratch.create().join("main");
    let tree = scratch.path().join("tree");
    std::fs::create_dir_all(&main).unwrap();
    git_in(&main, &["init", "-q"]);
    std::fs::write(main.join(".gitignore"), "ignored/\n*.log\n").unwrap();
    std::fs::write(main.join("a.txt"), "one\n").unwrap();
    git_in(&main, &["add", "-A"]);
    git_in(&main, &["commit", "-q", "-m", "first"]);
    git_in(&main, &["worktree", "add", "-q", "-b", "side", tree.to_str().unwrap()]);
    let head = git_in(&tree, &["rev-parse", "--short=9", "HEAD"]);
    assert_eq!(head.len(), 9, "{head}");

    // The place that matters: `.git` is a file here, and the three paths that were watched before are none of them.
    assert!(tree.join(".git").is_file(), "a worktree has a file for `.git`");
    for before in [".git/HEAD", ".git/refs", ".git/packed-refs"] {
        assert!(!tree.join(before).exists(), "{before} is not in a worktree");
    }

    // Nothing was changed: the nine digits of the commit.
    assert_eq!(stamp::id(&tree), head);

    // A file that is ignored (a log, a folder of builds) is no change.
    std::fs::create_dir_all(tree.join("ignored")).unwrap();
    std::fs::write(tree.join("ignored").join("x"), "x\n").unwrap();
    std::fs::write(tree.join("run.log"), "x\n").unwrap();
    assert_eq!(stamp::id(&tree), head, "a file that is ignored is not a change");

    // A file of the commit that is changed: `+` and seven digits, the same for the same change and another for another.
    std::fs::write(tree.join("a.txt"), "two\n").unwrap();
    let two = stamp::id(&tree);
    assert!(two.starts_with(&format!("{head}+")) && two.len() == 17 && two[10..].chars().all(|ch| ch.is_ascii_hexdigit()), "{two}");
    std::fs::write(tree.join("a.txt"), "three\n").unwrap();
    assert_ne!(stamp::id(&tree), two, "another change, another id");
    std::fs::write(tree.join("a.txt"), "two\n").unwrap();
    assert_eq!(stamp::id(&tree), two, "the same change, the same id");

    // A file that is new and not ignored is a change too: the change of `a.txt` is put back first, so that the new file is the only one.
    git_in(&tree, &["checkout", "--", "a.txt"]);
    std::fs::write(tree.join("new.txt"), "a\n").unwrap();
    let with_new = stamp::id(&tree);
    assert!(with_new.starts_with(&format!("{head}+")) && with_new.len() == 17 && with_new != two, "{with_new} {two}");
    std::fs::remove_file(tree.join("new.txt")).unwrap();

    // Nothing of it is left: the tree is its commit again, whatever was done to it.
    assert_eq!(stamp::id(&tree), head);

    // The files that cargo is told to watch are there, a commit of another branch (the checkout's) changes none of them, and a commit in the worktree changes one.
    let watched = stamp::watched(&tree);
    assert!(!watched.is_empty() && watched.iter().all(|path| path.exists()), "{watched:?}");
    let before = words_of(&watched);
    std::fs::write(main.join("a.txt"), "elsewhere\n").unwrap();
    git_in(&main, &["commit", "-q", "-a", "-m", "on the other branch"]);
    assert_eq!(words_of(&watched), before, "a commit of another branch is no reason to build again: {watched:?}");
    std::fs::write(tree.join("a.txt"), "four\n").unwrap();
    git_in(&tree, &["commit", "-q", "-a", "-m", "second"]);
    assert_ne!(words_of(&watched), before, "a commit in the worktree changes a file that cargo watches: {watched:?}");
    let second = git_in(&tree, &["rev-parse", "--short=9", "HEAD"]);
    assert_ne!(second, head);
    assert_eq!(stamp::id(&tree), second, "committed, the tree is clean and says its new commit");
}
