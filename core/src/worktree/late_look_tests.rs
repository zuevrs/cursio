//! A task is taken away on a look made in the same step (b4546, b4548). The pull request that GitHub merged is why the commits that no remote has are no loss (`Mode::Merged`), and that is
//! all it forgives: the command that the person gave to run just before the removal (`worktree_removed_command`, up to two minutes), an agent that was still writing and a person who
//! saved a file have had their time since the look, so git is asked WITHOUT `--force` and says no to what they wrote. These run a real git and a real shell; a test that finds no git says SKIPPED.

use super::own_command_tests::{a_task, git_ok, project, writes};
use super::*;

/// A commit in the folder of a task, with a file named after `word`: a commit that no remote has.
fn commit_in(folder: &Path, word: &str) {
    fs::write(folder.join(format!("{word}.txt")), format!("{word}\n")).unwrap();
    git_ok(folder, &["add", "."]);
    git_ok(folder, &["commit", "-q", "-m", word]);
}

#[test]
fn a_file_that_the_command_before_the_removal_wrote_keeps_a_task_whose_commits_a_merged_pull_request_forgave() {
    let Some((_scratch, project)) = project("late-merged") else { return };
    let (_, files) = a_task(&project, "fix");
    commit_in(&files.path, "work");
    let late = files.path.join("late.txt");
    // What the window and the clean-up pass ask for a task whose pull request GitHub merged: its commit is only here, and the person's command writes a file after the look.
    let done = archive_with(&project.top, &files.path, Mode::Merged, Some(&writes(&late))).unwrap();
    assert!(!done.removed && done.kept.is_some(), "a file that came after the look is work that would be lost: {done:?}");
    assert!(matches!(done.before, Setup::Done { .. }), "the command ran, in the folder: {:?}", done.before);
    assert!(late.is_file() && files.path.join("work.txt").is_file(), "the folder is as the command left it, with the task's own work");
    let listed = list(&project.top).unwrap();
    assert!(listed.iter().any(|entry| entry.origin == Origin::Task && whole(&entry.path) == whole(&files.path)), "and git still has the task: {listed:?}");
}

#[test]
fn a_merged_task_with_nothing_more_than_commits_that_no_remote_has_still_goes_and_what_is_not_committed_still_keeps_it() {
    let Some((_scratch, project)) = project("late-calm") else { return };
    // Nothing is written late: the task goes, as the merge meant, and its branch stays with the commit.
    let (_, calm) = a_task(&project, "calm");
    commit_in(&calm.path, "work");
    let done = archive_with(&project.top, &calm.path, Mode::Merged, None).unwrap();
    assert!(done.removed && done.kept.is_none() && !calm.path.exists() && !done.branch_deleted, "{done:?}");
    // What is not committed is a reason to keep it, as it is for the plain button.
    let (_, dirty) = a_task(&project, "dirty");
    commit_in(&dirty.path, "work");
    fs::write(dirty.path.join("file.txt"), "changed\n").unwrap();
    let kept = archive_with(&project.top, &dirty.path, Mode::Merged, None).unwrap();
    assert!(!kept.removed && kept.kept.is_some() && kept.state.changed == 1, "{kept:?}");
    assert_eq!(fs::read_to_string(dirty.path.join("file.txt")).unwrap(), "changed\n");
    // And the plain button, which has no merged pull request to say it, keeps the commit.
    let (_, only) = a_task(&project, "only");
    commit_in(&only.path, "work");
    let kept = archive(&project.top, &only.path, Mode::Remove).unwrap();
    assert!(!kept.removed && kept.kept.is_some() && kept.state.alone == 1, "{kept:?}");
}

#[cfg(feature = "gui")]
#[test]
fn the_clean_up_of_a_merged_task_keeps_it_when_the_command_wrote_a_file_after_the_look() {
    use super::clean::{self, What, Why};
    let Some((_scratch, project)) = project("late-clean") else { return };
    let (_, files) = a_task(&project, "fix");
    commit_in(&files.path, "work");
    let task = list(&project.top).unwrap().into_iter().find(|entry| whole(&entry.path) == whole(&files.path)).expect("the task is listed");
    let late = files.path.join("late.txt");
    let said = clean::remove(&project.top, &task, Mode::Merged, Some(&writes(&late)));
    assert!(matches!(said, Some(What::Stays(Why::Git(_)))), "git said no to the file that was written after the look: {said:?}");
    assert!(late.is_file() && files.path.is_dir(), "nothing was taken away");
}

/// A command that commits in the folder it runs in, with an author of its own: a person's command is whatever they wrote.
#[cfg(unix)]
fn commits_late(git: &Path) -> String {
    format!("'{}' -c user.name=Late -c user.email=late@example.com -c commit.gpgsign=false commit -q --no-verify --allow-empty -m late", git.display())
}

#[cfg(unix)]
#[test]
fn a_commit_that_the_command_before_the_removal_made_is_not_dropped_with_a_branch_that_was_merged_at_the_look() {
    let Some((_scratch, project)) = project("late-commit") else { return };
    let Some(git) = disk::git() else { return };
    // A task with nothing of its own: its branch is at the commit the base is at, so at the look it is merged, and the folder has nothing that git would lose with it.
    let (_, files) = a_task(&project, "fix");
    let branch = list(&project.top).unwrap().into_iter().find(|entry| whole(&entry.path) == whole(&files.path)).and_then(|entry| entry.branch).expect("the task has a branch");
    let done = archive_with(&project.top, &files.path, Mode::Remove, Some(&commits_late(&git))).unwrap();
    assert!(matches!(done.before, Setup::Done { .. }), "the command ran, in the folder: {:?}", done.before);
    assert!(done.removed && !files.path.exists(), "{done:?}");
    // The commit came after the look and is on the branch only: a branch that moved since is not the one that was merged, and it stays with its commit.
    assert!(!done.branch_deleted, "{done:?}");
    assert_eq!(git_ok(&project.top, &["log", "-1", "--format=%s", &format!("refs/heads/{branch}")]), "late", "the commit is where it was made");
}
