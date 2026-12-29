//! `commit_text` and `branch_beyond` on real repositories made in a scratch folder: what a commit and a branch say as text, which trunk a branch is told against, and the
//! names that git must never be given.

use super::*;
use crate::testkit::scratch::Scratch;

fn run(dir: &Path, args: &[&str]) {
    let mut command = std::process::Command::new(crate::disk::git().expect("git is here"));
    crate::testkit::git::hermetic(&mut command);
    let ran = command
        .current_dir(dir)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "init.defaultBranch=main", "-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .unwrap();
    assert!(ran.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&ran.stderr));
}

fn commit(dir: &Path, file: &str, text: &str, subject: &str) {
    std::fs::write(dir.join(file), text).unwrap();
    run(dir, &["add", file]);
    run(dir, &["commit", "-q", "-m", subject]);
}

/// `main` with two commits, a remote's copy of it that is one commit behind (`origin/main`), and `feature` with two commits of its own.
fn project(name: &str) -> Scratch {
    let scratch = Scratch::new(name);
    let dir = scratch.create();
    run(dir, &["init", "-q"]);
    commit(dir, "a.txt", "one\n", "Add a");
    commit(dir, "b.txt", "b\n", "Add b");
    run(dir, &["update-ref", "refs/remotes/origin/main", "HEAD~1"]);
    run(dir, &["checkout", "-q", "-b", "feature"]);
    commit(dir, "c.txt", "c\n", "Add c");
    commit(dir, "a.txt", "one\ntwo\n", "Give a a second line");
    scratch
}

fn oid_of(dir: &Path, rev: &str) -> String {
    git_ok(dir, &["rev-parse", rev], QUICK, true, None).unwrap().out().trim().to_string()
}

#[test]
fn a_commit_is_what_it_said_the_files_it_changed_and_its_patch() {
    if crate::disk::git().is_none() {
        return;
    }
    let project = project("mention-commit");
    let text = commit_text(&project, &oid_of(&project, "feature")).unwrap();
    for part in ["Give a a second line", "Test <test@example.invalid>", "a.txt | 1 +", "diff --git a/a.txt b/a.txt", "+two"] {
        assert!(text.contains(part), "{part:?} is in what a commit says: {text}");
    }
    assert!(!text.contains("c.txt"), "only the commit's own change, not the one before it: {text}");
    // A short hash and a branch's name are names of commits too.
    assert!(commit_text(&project, "HEAD~1").unwrap().contains("Add c"));
    assert!(commit_text(&project, &oid_of(&project, "feature")[..7]).unwrap().contains("Give a a second line"));
}

#[test]
fn a_branch_is_the_commits_it_has_that_the_trunk_has_not_and_the_change_they_make() {
    if crate::disk::git().is_none() {
        return;
    }
    let project = project("mention-branch");
    let beyond = branch_beyond(&project, "feature").unwrap();
    assert_eq!(beyond.base.as_deref(), Some("main"));
    assert_eq!(beyond.commits.len(), 2, "{:?}", beyond.commits);
    assert!(beyond.commits[0].contains("Give a a second line") && beyond.commits[1].contains("Add c"), "newest first: {:?}", beyond.commits);
    assert!(beyond.commits.iter().all(|line| !line.contains("Add b") && !line.contains("Add a")), "what the trunk has is not the branch's: {:?}", beyond.commits);
    assert!(beyond.patch.contains("+++ b/c.txt") && beyond.patch.contains("+two"), "{}", beyond.patch);
    assert!(!beyond.patch.contains("b.txt"), "the change is from where the two parted: {}", beyond.patch);
}

#[test]
fn the_trunk_is_told_against_the_remotes_copy_of_it_and_a_project_with_no_trunk_has_the_newest_commits_only() {
    if crate::disk::git().is_none() {
        return;
    }
    let project = project("mention-trunk");
    // `main` is a commit ahead of `origin/main`: that commit is what `main` has beyond it.
    let beyond = branch_beyond(&project, "main").unwrap();
    assert_eq!(beyond.base.as_deref(), Some("origin/main"));
    assert_eq!(beyond.commits.len(), 1, "{:?}", beyond.commits);
    assert!(beyond.commits[0].contains("Add b") && beyond.patch.contains("+++ b/b.txt"), "{beyond:?}");

    let scratch = Scratch::new("mention-no-trunk");
    let dir = scratch.create();
    run(dir, &["init", "-q", "-b", "dev"]);
    commit(dir, "a.txt", "one\n", "Add a");
    commit(dir, "b.txt", "b\n", "Add b");
    let beyond = branch_beyond(dir, "dev").unwrap();
    assert_eq!(beyond.base, None);
    assert_eq!(beyond.commits.len(), 2, "{:?}", beyond.commits);
    assert!(beyond.commits[0].contains("Add b"), "{:?}", beyond.commits);
    assert!(beyond.patch.is_empty(), "no trunk to be told against: {}", beyond.patch);
}

#[test]
fn a_branch_is_given_to_git_whole_and_a_tag_of_its_name_is_not_read_in_its_place() {
    if crate::disk::git().is_none() {
        return;
    }
    let project = project("mention-tag");
    // A tag called `feature` on the first commit: git reads a short name through the tags before the branches.
    run(&project, &["tag", "feature", "main~1"]);
    let beyond = branch_beyond(&project, "feature").unwrap();
    assert!(beyond.commits.iter().any(|line| line.contains("Give a a second line")), "the branch's commits, not the tag's: {:?}", beyond.commits);
}

#[test]
fn a_name_that_could_be_taken_for_an_option_a_range_a_path_or_a_pattern_is_not_given_to_git() {
    if crate::disk::git().is_none() {
        return;
    }
    let project = project("mention-hostile");
    for name in ["--output=/tmp/x", "-x", "a..b", "x y", "HEAD:a.txt", "a*", "~1", "", "a\nb", "@{u}"] {
        assert!(matches!(branch_beyond(&project, name), Err(Error::BadName { .. })), "the branch {name:?} is refused before git is asked");
    }
    for name in ["--output=/tmp/x", "-x", "HEAD..HEAD~1", "HEAD:a.txt", "a b", "", "x*"] {
        assert!(matches!(commit_text(&project, name), Err(Error::BadName { .. })), "the commit {name:?} is refused before git is asked");
    }
    assert!(branch_beyond(&project, "nope").is_err(), "a name that is no branch is git's to refuse");
    assert!(commit_text(&project, "0000000000000000000000000000000000000000").is_err());
}
