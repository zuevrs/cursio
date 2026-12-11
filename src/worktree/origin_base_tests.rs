//! Where a Task begins when the remote has its base further on (b445), and what a Task made on a base that only the remote has is measured
//! against. The remote is no server: its branch is a `refs/remotes/origin/...` that the test writes with `update-ref`, which is what a fetch
//! leaves. Nothing here fetches, as the code does not (no network).

use super::*;
use crate::testkit::small::{git_of, git_ok};

/// A repository `app` with `main` at one commit, in a folder of its own. Where there is no git, or it is refused its hooks folder (the sandbox
/// of an agent), the test is told so, as `SKIPPED`, and the answer is `None`.
fn repository(name: &str) -> Option<(PathBuf, PathBuf)> {
    if disk::git().is_none() {
        println!("SKIPPED: {name}: there is no git here");
        return None;
    }
    let dir = std::env::temp_dir().join(format!("cursio-worktree-origin-{name}-{}", std::process::id()));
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
    git_ok(&top, &["add", "."]);
    git_ok(&top, &["commit", "-q", "-m", "first"]);
    Some((crate::os_fs::canonical(&dir).unwrap(), crate::os_fs::canonical(&top).unwrap()))
}

/// A commit on top of where `HEAD` is, with a file named after `word`; its hash.
fn commit(top: &Path, word: &str) -> String {
    fs::write(top.join(format!("{word}.txt")), format!("{word}\n")).unwrap();
    git_ok(top, &["add", "."]);
    git_ok(top, &["commit", "-q", "-m", word]);
    git_ok(top, &["rev-parse", "HEAD"])
}

/// What the last fetch left of a branch of the remote.
fn remote_has(top: &Path, branch: &str, commit: &str) {
    git_ok(top, &["update-ref", &format!("refs/remotes/origin/{branch}"), commit]);
}

/// `main` is at its first commit, and the remote's `main` is one commit on: the person has not pulled.
fn local_behind(top: &Path) -> String {
    let first = git_ok(top, &["rev-parse", "HEAD"]);
    let theirs = commit(top, "theirs");
    remote_has(top, "main", &theirs);
    git_ok(top, &["reset", "-q", "--hard", &first]);
    theirs
}

/// `feature/x` is a branch that only the remote has: one commit on top of `main`, and no local branch of that name.
fn only_the_remote_has_feature(top: &Path) -> String {
    git_ok(top, &["checkout", "-q", "-b", "feature/x"]);
    let theirs = commit(top, "x");
    remote_has(top, "feature/x", &theirs);
    git_ok(top, &["checkout", "-q", "main"]);
    git_ok(top, &["branch", "-q", "-D", "feature/x"]);
    theirs
}

fn planned(top: &Path, base: Option<&str>) -> Plan {
    plan(&look(top).unwrap(), "try-it", base, &Options::default()).unwrap()
}

/// How the task that was made stands against what it is compared with.
fn standing(top: &Path) -> State {
    let entries = list(top).unwrap();
    state_of(&entries[1], &entries[0])
}

#[test]
fn a_task_begins_at_the_remotes_branch_when_the_local_one_is_behind() {
    let Some((dir, top)) = repository("behind") else { return };
    let theirs = local_behind(&top);
    let plan = planned(&top, None);
    assert_eq!(plan.base_commit, theirs, "the local `main` has not been pulled, and the Task begins where the remote's is");
    assert_eq!(plan.base, "origin/main", "and it says what it was made from");
    let made = make(&plan, false).unwrap();
    assert_eq!(git_ok(&made.path, &["rev-parse", "HEAD"]), theirs);
    // A Task that has not been touched has nothing in front of what it began at, and nothing to lose, and it is not blamed for the commits that
    // the local branch lacks.
    let fresh = standing(&top);
    assert_eq!((fresh.changed, fresh.ahead, fresh.alone, fresh.merged), (0, 0, 0, true), "{fresh:?}");
    assert_eq!(fresh.words(), "nothing to lose; merged into origin/main");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_task_begins_at_the_local_branch_when_it_is_ahead_level_or_has_gone_another_way() {
    let Some((dir, top)) = repository("local") else { return };
    let first = git_ok(&top, &["rev-parse", "HEAD"]);

    // Level: the remote's branch is where the local one is.
    remote_has(&top, "main", &first);
    let level = planned(&top, None);
    assert_eq!((level.base.as_str(), level.base_commit.as_str()), ("main", first.as_str()), "level");

    // Ahead: the person has committed what the remote does not have.
    let mine = commit(&top, "mine");
    let ahead = planned(&top, None);
    assert_eq!((ahead.base.as_str(), ahead.base_commit.as_str()), ("main", mine.as_str()), "ahead: the commits of the person are not left behind");

    // Gone another way: both have a commit that the other does not.
    git_ok(&top, &["checkout", "-q", "-b", "elsewhere", &first]);
    let theirs = commit(&top, "theirs");
    git_ok(&top, &["checkout", "-q", "main"]);
    git_ok(&top, &["branch", "-q", "-D", "elsewhere"]);
    remote_has(&top, "main", &theirs);
    let apart = planned(&top, None);
    assert_eq!((apart.base.as_str(), apart.base_commit.as_str()), ("main", mine.as_str()), "diverged: the local branch is the person's word");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_tag_a_commit_and_head_never_move_to_a_name_that_the_remote_shares() {
    let Some((dir, top)) = repository("not-branches") else { return };
    let first = git_ok(&top, &["rev-parse", "HEAD"]);
    git_ok(&top, &["tag", "v1"]);
    // The remote has a branch `v1` and a `HEAD` that are further on: a tag is a tag, and where the person is is where the person is.
    let theirs = commit(&top, "theirs");
    remote_has(&top, "v1", &theirs);
    remote_has(&top, "main", &theirs);
    git_ok(&top, &["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main"]);
    git_ok(&top, &["reset", "-q", "--hard", &first]);
    for base in ["v1", "HEAD", &first[..10]] {
        let plan = planned(&top, Some(base));
        assert_eq!((plan.base.as_str(), plan.base_commit.as_str()), (base, first.as_str()), "base {base}");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_branch_that_only_the_remote_has_is_taken_from_there_and_is_called_by_that_name() {
    let Some((dir, top)) = repository("remote-only") else { return };
    let theirs = only_the_remote_has_feature(&top);
    let plan = planned(&top, Some("feature/x"));
    assert_eq!(plan.base_commit, theirs, "it begins where the remote's branch is");
    assert_eq!(plan.base, "origin/feature/x", "and the name that is kept is one that git can find again");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn state_of_a_task_on_an_origin_only_base_still_counts_against_it() {
    let Some((dir, top)) = repository("remote-only-state") else { return };
    only_the_remote_has_feature(&top);
    // The project is on `main`, which does not have what `feature/x` has: a Task that is counted against `main` is blamed for a commit that
    // is not its own.
    let made = make(&planned(&top, Some("feature/x")), false).unwrap();
    assert!(made.path.exists());
    let fresh = standing(&top);
    assert_eq!(fresh.base, "origin/feature/x", "{fresh:?}");
    assert_eq!((fresh.changed, fresh.ahead, fresh.alone, fresh.merged), (0, 0, 0, true), "{fresh:?}");
    assert_eq!(fresh.words(), "nothing to lose; merged into origin/feature/x");
    // Its own work is counted from there.
    fs::write(made.path.join("work.txt"), "work\n").unwrap();
    git_ok(&made.path, &["add", "."]);
    git_ok(&made.path, &["commit", "-q", "-m", "work"]);
    let worked = standing(&top);
    assert_eq!((worked.base.as_str(), worked.ahead, worked.alone, worked.merged), ("origin/feature/x", 1, 1, false), "{worked:?}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_task_that_was_marked_with_the_bare_name_of_an_origin_only_base_counts_against_the_remote_branch() {
    let Some((dir, top)) = repository("remote-only-old") else { return };
    only_the_remote_has_feature(&top);
    let made = make(&planned(&top, Some("feature/x")), false).unwrap();
    // A Task of before: its mark has the name as it was asked for, `feature/x`, which git does not know as it is.
    let admin = git_dir_of(&made.path).unwrap();
    let mut marker = read_marker(&admin).unwrap();
    marker.base = "feature/x".to_string();
    write_marker(&admin, &marker).unwrap();
    let fresh = standing(&top);
    assert_eq!(fresh.base, "origin/feature/x", "{fresh:?}");
    assert_eq!((fresh.changed, fresh.ahead, fresh.alone, fresh.merged), (0, 0, 0, true), "{fresh:?}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_remote_that_is_not_called_origin_is_the_projects_remote_all_the_same() {
    let Some((dir, top)) = repository("remote-up") else { return };
    git_ok(&top, &["remote", "add", "origin", "https://example.invalid/app.git"]);
    let theirs = only_the_remote_has_feature(&top);
    git_ok(&top, &["remote", "rename", "origin", "up"]);
    let project = look(&top).unwrap();
    assert_eq!(project.remote_branches, ["feature/x"], "the branch that only the remote has is listed, as `origin`'s would be");
    let said = plan_on(&project, "nope", "no-such-branch", None, &Options::default()).unwrap_err();
    assert_eq!(said, "there is no branch called no-such-branch, here or at up");
    // A Task that begins at that branch is called by the name that git finds again, and is counted against it.
    let plan = planned(&top, Some("feature/x"));
    assert_eq!((plan.base.as_str(), plan.base_commit.as_str()), ("up/feature/x", theirs.as_str()));
    make(&plan, false).unwrap();
    let fresh = standing(&top);
    assert_eq!(fresh.base, "up/feature/x", "{fresh:?}");
    // And one is made on the branch itself, which is made here where the remote's is and follows it.
    let on = plan_on(&look(&top).unwrap(), "on-up", "feature/x", None, &Options::default()).unwrap();
    assert_eq!(on.start, Start::Remote);
    let made = make(&on, false).unwrap();
    assert_eq!(git_ok(&made.path, &["rev-parse", "HEAD"]), theirs);
    assert_eq!(git_ok(&made.path, &["rev-parse", "--abbrev-ref", "feature/x@{upstream}"]), "up/feature/x");
    let _ = fs::remove_dir_all(&dir);
}
