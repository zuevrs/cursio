//! A Task on a branch that is there already (b2988): one of the project's that no folder has checked out, or one that only the remote has. The branch is the
//! person's own, so archiving the Task takes its folder and never the branch, merged or not. The remote is no server: a clone has `origin` in its config, and the
//! test writes the remote's branch as a `refs/remotes/origin/...` with `update-ref`, which is what a fetch leaves.

use super::*;

/// A git of the test's own: none of the user's settings are read or touched.
fn git_of(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(disk::git().expect("git"))
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "init.defaultBranch=main"])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", crate::os_paths::null_device())
        .env("GIT_CONFIG_SYSTEM", crate::os_paths::null_device())
        .output()
        .unwrap()
}

fn git_ok(dir: &Path, args: &[&str]) -> String {
    let said = git_of(dir, args);
    assert!(said.status.success(), "{args:?}: {}", String::from_utf8_lossy(&said.stderr));
    String::from_utf8_lossy(&said.stdout).trim().to_string()
}

/// A repository `app` with `main` at one commit, in a folder of its own. Where there is no git, or it is refused its hooks folder (the sandbox of an agent), the
/// test is told so, as `SKIPPED`, and the answer is `None`.
fn repository(name: &str) -> Option<(PathBuf, PathBuf)> {
    if disk::git().is_none() {
        println!("SKIPPED: {name}: there is no git here");
        return None;
    }
    let dir = std::env::temp_dir().join(format!("cursio-worktree-existing-{name}-{}", std::process::id()));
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
    git_ok(&top, &["config", "core.autocrlf", "false"]);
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

/// A branch of the person's own, one commit on top of `main`, that is not checked out.
fn a_branch_with_a_commit(top: &Path, branch: &str) -> String {
    git_ok(top, &["checkout", "-q", "-b", branch]);
    let tip = commit(top, "work");
    git_ok(top, &["checkout", "-q", "main"]);
    tip
}

/// `feature/x` is a branch that only the remote has: one commit on top of `main`, and no local branch of that name. The remote is a folder that is not there: git
/// reads its name and where its branches are kept from the config, and goes to it only to fetch.
fn only_the_remote_has_feature(top: &Path) -> String {
    let theirs = a_branch_with_a_commit(top, "feature/x");
    git_ok(top, &["remote", "add", "origin", &top.with_file_name("origin.git").to_string_lossy()]);
    git_ok(top, &["update-ref", "refs/remotes/origin/feature/x", &theirs]);
    git_ok(top, &["branch", "-q", "-D", "feature/x"]);
    theirs
}

fn branch_is_there(top: &Path, branch: &str) -> bool {
    !git_ok(top, &["branch", "--list", branch]).is_empty()
}

/// The task on `branch` that `plan_on` plans and `make` makes, in a project that is looked at again.
fn made_on(top: &Path, name: &str, branch: &str) -> (Plan, Made) {
    let plan = plan_on(&look(top).unwrap(), name, branch, None, &Options::default()).unwrap();
    let made = make(&plan, false).unwrap();
    (plan, made)
}

#[test]
fn a_task_on_a_branch_that_is_there_is_made_on_it_and_archiving_it_keeps_the_branch_though_it_is_merged() {
    let Some((dir, top)) = repository("merged") else { return };
    // Level with `main`, so that everything it has is in `main`: the branch that a task of Cursio's own would be taken away with.
    git_ok(&top, &["branch", "feature/room"]);
    let project = look(&top).unwrap();
    assert!(project.branches.contains(&"feature/room".to_string()) && !project.in_use.contains(&"feature/room".to_string()), "{project:?}");
    let (plan, made) = made_on(&top, "room", "feature/room");
    assert_eq!((plan.start, plan.branch.as_str()), (Start::Existing, "feature/room"));
    assert_eq!(made.branch, "feature/room");
    assert_eq!(git_ok(&made.path, &["symbolic-ref", "--short", "HEAD"]), "feature/room", "the folder is on the branch itself");
    let entries = list(&top).unwrap();
    assert!(entries[1].adopted && entries[1].origin.made(), "the folder is Cursio's, and the branch is not: {:?}", entries[1]);
    let standing = state_of(&entries[1], &entries[0]);
    assert!(standing.adopted && standing.merged && !standing.at_risk(), "{standing:?}");
    let done = archive(&top, &made.path, Mode::Remove).unwrap();
    assert!(done.removed && !done.branch_deleted, "the folder goes, and the branch does not: {done:?}");
    assert!(!made.path.exists());
    assert!(branch_is_there(&top, "feature/room"), "the person's own branch is still there");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_task_made_the_usual_way_still_has_its_merged_branch_taken_away() {
    let Some((dir, top)) = repository("usual") else { return };
    let plan = plan(&look(&top).unwrap(), "usual", None, &Options::default()).unwrap();
    assert_eq!(plan.start, Start::New);
    let made = make(&plan, false).unwrap();
    let entries = list(&top).unwrap();
    assert!(!entries[1].adopted, "{:?}", entries[1]);
    let done = archive(&top, &made.path, Mode::Remove).unwrap();
    assert!(done.removed && done.branch_deleted, "a branch that Cursio made, with nothing on it, goes with the task: {done:?}");
    assert!(!branch_is_there(&top, "cursio/usual"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn commits_that_only_a_branch_of_the_person_has_do_not_hold_archiving_back_and_stay_on_the_branch() {
    let Some((dir, top)) = repository("alone") else { return };
    let tip = a_branch_with_a_commit(&top, "feature/room");
    let (_, made) = made_on(&top, "room", "feature/room");
    let entries = list(&top).unwrap();
    let standing = state_of(&entries[1], &entries[0]);
    assert_eq!((standing.alone, standing.ahead, standing.changed), (1, 1, 0), "{standing:?}");
    assert!(!standing.at_risk(), "the branch stays with its commit, on a name that the person knows");
    assert!(State { adopted: false, ..standing.clone() }.at_risk(), "a branch that Cursio made, with the same commit, is what it always was: a risk");
    let done = archive(&top, &made.path, Mode::Remove).unwrap();
    assert!(done.removed && !done.branch_deleted, "{done:?}");
    assert_eq!(git_ok(&top, &["rev-parse", "feature/room"]), tip, "the commit is where it was");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_is_not_committed_still_holds_archiving_back_on_a_branch_of_the_person() {
    let Some((dir, top)) = repository("dirty") else { return };
    git_ok(&top, &["branch", "feature/room"]);
    let (_, made) = made_on(&top, "room", "feature/room");
    fs::write(made.path.join("loose.txt"), "not committed\n").unwrap();
    let done = archive(&top, &made.path, Mode::Remove).unwrap();
    assert!(!done.removed && done.kept.as_deref().is_some_and(|why| why.contains("loose.txt") || why.contains("1 file")), "{done:?}");
    assert!(made.path.exists() && branch_is_there(&top, "feature/room"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_branch_that_only_the_remote_has_is_made_here_where_the_remote_is_and_follows_it() {
    let Some((dir, top)) = repository("remote") else { return };
    let theirs = only_the_remote_has_feature(&top);
    let project = look(&top).unwrap();
    assert!(project.remote_branches.contains(&"feature/x".to_string()), "{project:?}");
    assert!(!project.branches.contains(&"feature/x".to_string()), "no branch of that name is here");
    let (plan, made) = made_on(&top, "ex", "feature/x");
    assert_eq!(plan.start, Start::Remote);
    assert_eq!(git_ok(&made.path, &["symbolic-ref", "--short", "HEAD"]), "feature/x");
    assert_eq!(git_ok(&made.path, &["rev-parse", "HEAD"]), theirs, "it begins where the remote's branch is");
    assert_eq!(git_ok(&top, &["rev-parse", "--abbrev-ref", "feature/x@{upstream}"]), "origin/feature/x", "and follows it");
    let entries = list(&top).unwrap();
    assert!(!entries[1].adopted, "this branch is one that Cursio made here, and goes by the rules of a branch of its own: {:?}", entries[1]);
    let standing = state_of(&entries[1], &entries[0]);
    assert_eq!((standing.alone, standing.changed), (0, 0), "the remote has what the branch has: {standing:?}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_branch_that_a_folder_has_checked_out_is_refused_with_that_folder_named() {
    let Some((dir, top)) = repository("busy") else { return };
    git_ok(&top, &["branch", "feature/room"]);
    let project = look(&top).unwrap();
    assert!(project.in_use.contains(&"main".to_string()));
    let said = plan_on(&project, "again", "main", None, &Options::default()).unwrap_err();
    assert!(said.starts_with("main is checked out in ") && said.contains(&*top.to_string_lossy()), "the project's own folder is named: {said}");
    let (_, made) = made_on(&top, "room", "feature/room");
    let said = plan_on(&look(&top).unwrap(), "second", "feature/room", None, &Options::default()).unwrap_err();
    assert!(said.contains("is checked out in") && said.contains("room"), "the first task's folder is named: {said}");
    assert!(made.path.exists(), "nothing was made or undone by the refusal");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_branch_that_is_nowhere_and_a_name_that_git_does_not_take_are_refused_before_anything_is_made() {
    let Some((dir, top)) = repository("nowhere") else { return };
    let project = look(&top).unwrap();
    let said = plan_on(&project, "x", "no-such-branch", None, &Options::default()).unwrap_err();
    assert_eq!(said, "there is no branch called no-such-branch, here or at origin");
    for bad in ["-x", "a b", "feature/", "a..b", ""] {
        let said = plan_on(&project, "x", bad, None, &Options::default()).unwrap_err();
        assert!(said.starts_with("git does not take"), "{bad:?}: {said}");
    }
    assert_eq!(list(&top).unwrap().len(), 1, "no folder was made");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_marker_of_before_says_nothing_of_the_branch_and_so_every_branch_of_it_was_made_for_the_task() {
    let older = "name = \"t\"\nbase = \"main\"\nbranch = \"cursio/t\"\nmade = 1\n";
    let marker: Marker = toml::from_str(older).unwrap();
    assert!(!marker.adopted);
    let kept: Marker = toml::from_str(&toml::to_string(&Marker { adopted: true, ..marker }).unwrap()).unwrap();
    assert!(kept.adopted, "what is written is read again");
}

#[test]
fn the_command_line_makes_a_task_on_a_branch_that_is_there_and_does_not_take_it_with_a_new_name_for_one() {
    let Some((dir, top)) = repository("cli") else { return };
    git_ok(&top, &["branch", "feature/room"]);
    let repo = top.to_string_lossy().into_owned();
    let words = |parts: &[&str]| parts.iter().map(|part| part.to_string()).collect::<Vec<String>>();
    for clash in ["--base", "--branch"] {
        let said = new_task_in(&Config::default(), &words(&["x", "--on", "feature/room", clash, "main", "--repo", &repo])).unwrap_err();
        assert!(said.starts_with("--on takes a branch that is there already"), "{clash}: {said}");
    }
    assert_eq!(list(&top).unwrap().len(), 1, "nothing was made by a refusal");
    assert_eq!(new_task_in(&Config::default(), &words(&["room", "--on", "feature/room", "--repo", &repo])), Ok(0));
    let entries = list(&top).unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!((entries[1].branch.as_deref(), entries[1].adopted, entries[1].name.as_str()), (Some("feature/room"), true, "room"));
    let _ = fs::remove_dir_all(&dir);
}
