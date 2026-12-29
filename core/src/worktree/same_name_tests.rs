//! Two tasks that share a name are told apart, not picked (`build155_thread_holds_from_tern`, C3; Tern 0.9.11 mixed up worktrees that had one
//! folder name). `find_made` takes a task by its name, its branch or its folder, and `cursio worktree archive` takes away what it found: the
//! first of two tasks that are both called `fix` is not the one that was meant. The folder is the one word that no two tasks share, so it
//! always says which; a name or a branch that two tasks answer to is an error that names each folder, and nothing is taken away.
//! There is no git in these tests: the entries are the data that `list` hands over.

use super::*;

/// A task of this name, in this folder, on this branch.
fn task(path: &str, name: &str, branch: &str) -> Entry {
    Entry {
        path: PathBuf::from(path),
        head: "0123456".into(),
        branch: Some(branch.into()),
        locked: false,
        prunable: false,
        origin: Origin::Task,
        name: name.into(),
        base: None,
        adopted: false,
        copied: Vec::new(),
        manifest: BTreeMap::new(),
    }
}

/// Somebody's own worktree, which Cursio did not make and never takes away.
fn theirs(path: &str, name: &str) -> Entry {
    Entry { origin: Origin::Other, ..task(path, name, "their-branch") }
}

#[test]
fn two_tasks_with_one_folder_name_are_told_apart() {
    let entries = [task("/work/a/fix", "fix", "cursio/fix"), task("/work/b/fix", "fix", "cursio/fix-again"), task("/work/c/other", "other", "cursio/other")];
    let said = find_made(&entries, "fix").expect_err("a name that two tasks answer to is not guessed");
    assert!(said.starts_with("2 tasks are called fix"), "{said}");
    assert!(said.contains("/work/a/fix") && said.contains("/work/b/fix") && !said.contains("/work/c/other"), "each folder that it could be is named, and no other: {said}");
    // The folder says which, and so does a branch that only one of them has, and a name that only one has.
    assert_eq!(find_made(&entries, "/work/b/fix").unwrap().branch.as_deref(), Some("cursio/fix-again"));
    assert_eq!(find_made(&entries, "/work/a/fix").unwrap().branch.as_deref(), Some("cursio/fix"));
    assert_eq!(find_made(&entries, "cursio/fix-again").unwrap().path, Path::new("/work/b/fix"));
    assert_eq!(find_made(&entries, "other").unwrap().path, Path::new("/work/c/other"));
}

#[test]
fn a_name_that_one_task_has_still_finds_it_and_one_that_none_has_still_lists_the_names() {
    let entries = [task("/work/a/fix", "fix", "cursio/fix"), theirs("/work/b/fix", "fix"), task("/work/c/other", "other", "cursio/other")];
    // A worktree that is somebody's own has the same folder name and is not a task: it is not counted, so the one task is the one.
    assert_eq!(find_made(&entries, "fix").unwrap().path, Path::new("/work/a/fix"));
    let said = find_made(&entries, "missing").expect_err("no task has this name");
    assert_eq!(said, "no task is called missing (fix, other)");
    assert_eq!(find_made(&[], "x").expect_err("there are none"), "no task is called x (there are none)");
}

#[test]
fn three_tasks_that_answer_to_one_name_are_all_named() {
    let entries = [task("/w/1/t", "t", "cursio/t"), task("/w/2/t", "t", "cursio/t2"), task("/w/3/t", "t", "cursio/t3")];
    let said = find_made(&entries, "t").expect_err("three of them");
    assert!(said.starts_with("3 tasks are called t"), "{said}");
    assert!(["/w/1/t", "/w/2/t", "/w/3/t"].iter().all(|folder| said.contains(folder)), "{said}");
}
