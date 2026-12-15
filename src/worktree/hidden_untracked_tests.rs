//! A person who keeps `status.showUntrackedFiles = no` in the repository's own config (to make `git status` quick in a big tree) does not hide a
//! new file from Cursio (`b230`). Every `git status` that Cursio asks names `--untracked-files`, which the command line has over the config, so the
//! Archive check counts the file and a task with new work in it is not taken away (without the word, `git worktree remove` would take it, for it
//! looks at `git status` as the config says), and the Changes list, the counts of the panel and the chip of the branch show it.

use super::*;
use crate::testkit::small::{git_of, git_ok};

/// A repository with one commit, in a folder of its own. Where there is no git, or it is refused its hooks folder (the sandbox of an agent),
/// the test is told so, as `SKIPPED`, and the answer is `None`.
fn repository(name: &str) -> Option<(PathBuf, PathBuf)> {
    if disk::git().is_none() {
        println!("SKIPPED: {name}: there is no git here");
        return None;
    }
    let dir = std::env::temp_dir().join(format!("cursio-worktree-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let top = dir.join("app");
    fs::create_dir_all(&top).unwrap();
    fs::write(top.join("file.txt"), "hello\n").unwrap();
    let init = git_of(&top, &["init", "-q"]);
    if !init.status.success() {
        let said = String::from_utf8_lossy(&init.stderr);
        if said.contains(".git/hooks") && said.contains("Operation not permitted") {
            println!("SKIPPED: {name}: git is refused its hooks folder here (Operation not permitted)");
            let _ = fs::remove_dir_all(&dir);
            return None;
        }
        panic!("init: {said}");
    }
    // The files of the task are written by the git that Cursio runs, with whatever `core.autocrlf` the machine has (Git for Windows sets it on): it
    // is put off in the repository, so that the file that is checked out is the file that was committed and what is looked at is the new file.
    git_ok(&top, &["config", "core.autocrlf", "false"]);
    git_ok(&top, &["add", "."]);
    git_ok(&top, &["commit", "-q", "-m", "first"]);
    Some((crate::os_fs::canonical(&dir).unwrap(), crate::os_fs::canonical(&top).unwrap()))
}

#[test]
fn a_new_file_is_not_hidden_from_cursio_by_a_repository_that_does_not_show_new_files() {
    let Some((dir, top)) = repository("hidden-new-file") else { return };
    git_ok(&top, &["config", "status.showUntrackedFiles", "no"]);
    let project = look(&top).unwrap();
    let made = make(&plan(&project, "work", None, &Options::default()).unwrap(), false).unwrap();
    fs::write(made.path.join("new.txt"), "the work of the task\n").unwrap();
    assert_eq!(git_ok(&made.path, &["status", "--porcelain"]), "", "the premise: git, as the config tells it, does not say the new file");

    // The Archive check counts the file ...
    let mut entries = list(&top).unwrap();
    let at = entries.iter().position(|entry| entry.name == "work").expect("the task is listed");
    let (task, main) = (entries.remove(at), entries.remove(0));
    let state = state_of(&task, &main);
    assert_eq!((state.changed, state.files.as_slice()), (1, ["new.txt".to_string()].as_slice()), "{state:?}");
    // ... and the task with new work in it is not taken away.
    let kept = archive(&top, &made.path, Mode::Remove).unwrap();
    assert!(!kept.removed && kept.kept.as_deref().is_some_and(|why| why.contains("1 file with changes")), "{kept:?}");
    assert_eq!(fs::read_to_string(made.path.join("new.txt")).unwrap(), "the work of the task\n", "the file is where it was");

    // The Changes list ...
    let list = crate::gitops::status(&made.path).unwrap();
    assert!(list.files.iter().any(|file| file.path == "new.txt" && file.untracked), "{:?}", list.files);
    // ... the changes that the panel counts ...
    let counted = disk::status(&made.path).unwrap();
    assert!(counted.iter().any(|change| change.path == "new.txt"), "{counted:?}");
    // ... and the chip of the branch.
    assert_eq!(disk::branch_status(&made.path).map(|status| status.dirty), Some(1));

    let _ = fs::remove_dir_all(&dir);
}

/// The count that a helper is told, before its Worktree is made from the last commit, of the files that the Worktree will not have: a new file is one of them.
#[test]
fn the_count_of_changes_that_a_helper_is_told_has_the_new_file_of_a_repository_that_does_not_show_new_files() {
    let Some((dir, top)) = repository("hidden-helper-count") else { return };
    git_ok(&top, &["config", "status.showUntrackedFiles", "no"]);
    fs::write(top.join("new.txt"), "the work that is not committed\n").unwrap();
    assert_eq!(git_ok(&top, &["status", "--porcelain"]), "", "the premise: git, as the config tells it, does not say the new file");
    let looked = crate::helper_worktree::look_repo(&top);
    match looked.repo {
        crate::helper_worktree::Repo::Ready(ready) => assert_eq!(ready.changed, Some(1), "the new file is counted: {ready:?}"),
        other => panic!("a repository with a commit is ready: {other:?}"),
    }
    let _ = fs::remove_dir_all(&dir);
}
