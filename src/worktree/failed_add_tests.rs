//! A Worktree that git cannot make leaves no branch behind. Git makes the new branch first and the folder after, so a file where the folders for the Worktrees are to be made stopped it with the branch
//! made: the next try found the name taken, or was given the next number. The file is now said before anything is made; a branch that was made for a folder that then could not be is taken away again, and
//! only that one: a branch that was there, that somebody made at the same moment (it is at the same commit too), that has moved on or that a folder has checked out is never taken. Real git, in folders of the
//! test's own; no repository of a person's is read or written.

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

/// A project `app` with `main` at one commit, in a folder of its own. Where there is no git, or it is refused its hooks folder (the sandbox of an agent), the test is told so, as `SKIPPED`, and
/// the answer is `None`.
fn repository(name: &str) -> Option<(PathBuf, PathBuf)> {
    if disk::git().is_none() {
        println!("SKIPPED: {name}: there is no git here");
        return None;
    }
    let dir = std::env::temp_dir().join(format!("cursio-worktree-failed-add-{name}-{}", std::process::id()));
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

/// The branches that begin with `under` (`cursio` for the ones that a task is given), by their short names.
fn branches(top: &Path, under: &str) -> Vec<String> {
    git_ok(top, &["for-each-ref", "--format=%(refname:short)", &format!("refs/heads/{under}")]).lines().map(str::to_string).collect()
}

/// The name that the Thread gives the words of a first message: the one they make, with a number after it where a branch of that name is there, or its folder.
fn named_from(project: &Project, words: &str) -> String {
    name_for(words, |name| project.branches.contains(&branch_for(None, name)) || place(&project.main, name, None).is_some_and(|folder| folder.exists()))
}

/// A project where a FILE stands where the folder that holds the Worktrees of the project is to be made, and that folder.
fn with_a_file_in_the_way(name: &str) -> Option<(PathBuf, PathBuf, PathBuf)> {
    let (dir, top) = repository(name)?;
    let holder = holder(&top, None).unwrap();
    fs::write(&holder, "not a folder\n").unwrap();
    Some((dir, top, holder))
}

#[test]
fn a_file_where_the_worktrees_are_kept_stops_a_new_one_before_a_branch_is_made_and_the_same_words_are_then_made_whole() {
    let Some((dir, top, holder)) = with_a_file_in_the_way("auto") else { return };
    let words = "fix the build";
    let project = look(&top).unwrap();
    let name = named_from(&project, words);
    assert_eq!(name, "fix-the-build");
    let planned = plan(&project, &name, None, &Options::default()).unwrap();
    let said = make_files(&planned).unwrap_err();
    assert!(said.starts_with("cannot make a worktree of the project: "), "{said}");
    assert!(said.ends_with(" is not a folder") && said.contains("app-worktrees"), "the file that stands in the way is named: {said}");
    assert_eq!(fs::read_to_string(&holder).unwrap(), "not a folder\n", "the file is as it was");
    assert!(branches(&top, "cursio").is_empty(), "no branch is left for a folder that was never made: {:?}", branches(&top, "cursio"));
    assert_eq!(list(&top).unwrap().len(), 1, "no Worktree is listed");
    assert_eq!(halt::left_behind(&planned, None), None, "nothing is left in the place of the Worktree to be told of");

    // The person takes the file away, and the same words are sent again.
    fs::remove_file(&holder).unwrap();
    let project = look(&top).unwrap();
    assert_eq!(named_from(&project, words), "fix-the-build", "the name is free again, and is not given a number");
    let again = plan(&project, "fix-the-build", None, &Options::default()).unwrap();
    let made = make_files(&again).unwrap();
    assert_eq!(made.branch, "cursio/fix-the-build");
    assert_eq!(made.path, crate::os_fs::canonical(&holder.join("fix-the-build")).unwrap());
    assert!(holder.is_dir() && made.path.join("file.txt").is_file(), "the holder is a folder now, and the Worktree has the project's files");
    assert_eq!(branches(&top, "cursio"), ["cursio/fix-the-build"], "one branch, the one of the Worktree");
    assert_eq!(git_ok(&made.path, &["symbolic-ref", "--short", "HEAD"]), "cursio/fix-the-build");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_name_that_was_asked_for_is_not_taken_by_a_refused_try_and_neither_is_a_branch_that_was_asked_for() {
    for (label, branch) in [("name", None), ("branch", Some("mine/fix-the-build".to_string()))] {
        let Some((dir, top, holder)) = with_a_file_in_the_way(&format!("asked-{label}")) else { return };
        let options = Options { branch: branch.clone(), ..Options::default() };
        let wanted = branch.clone().unwrap_or_else(|| "cursio/fix-the-build".to_string());
        let planned = plan(&look(&top).unwrap(), "fix-the-build", None, &options).unwrap();
        let said = make_files(&planned).unwrap_err();
        assert!(said.contains("is not a folder"), "{label}: {said}");
        assert!(!branches(&top, "").contains(&wanted), "{label}: no branch of the name asked for is left: {:?}", branches(&top, ""));

        fs::remove_file(&holder).unwrap();
        // The same name is asked for again: it is not refused as taken, and is made as it was asked for.
        let again = plan(&look(&top).unwrap(), "fix-the-build", None, &options).expect("the name that was asked for is free");
        assert_eq!(again.branch, wanted, "{label}");
        let made = make_files(&again).unwrap();
        assert_eq!(made.branch, wanted, "{label}");
        assert!(branches(&top, "").contains(&wanted), "{label}");
        let _ = fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_branch_that_somebody_made_after_the_plan_is_never_taken_away_at_the_same_commit_or_at_another() {
    for (label, other) in [("same", false), ("other", true)] {
        let Some((dir, top)) = repository(&format!("theirs-{label}")) else { return };
        let planned = plan(&look(&top).unwrap(), "fix-the-build", None, &Options::default()).unwrap();
        // Another call made the same name at the same moment, or the person did, after the plan had looked: the plan's own commit, or a newer one.
        let theirs = if other { commit(&top, "newer") } else { planned.base_commit.clone() };
        git_ok(&top, &["branch", "cursio/fix-the-build", &theirs]);
        let said = create(&planned).err().expect("the name is taken, and the Worktree is refused");
        assert!(said.starts_with("cannot make a worktree of the project: ") && said.contains("already exists"), "{label}: {said}");
        assert_eq!(branches(&top, "cursio"), ["cursio/fix-the-build"], "{label}: their branch is still there");
        assert_eq!(git_ok(&top, &["rev-parse", "cursio/fix-the-build"]), theirs, "{label}: and where it was");
        assert!(!planned.path.exists() && list(&top).unwrap().len() == 1, "{label}: nothing was made for it");
        let _ = fs::remove_dir_all(&dir);
    }
}

#[test]
fn two_calls_that_make_one_name_at_once_leave_the_branch_to_the_one_that_made_it() {
    let Some((dir, top)) = repository("both") else { return };
    let one = plan(&look(&top).unwrap(), "same", None, &Options::default()).unwrap();
    let two = Plan { name: "same-again".to_string(), path: one.path.with_file_name("same-again"), ..one.clone() };
    let (first, second) = std::thread::scope(|scope| {
        let first = scope.spawn(|| create(&one));
        let second = scope.spawn(|| create(&two));
        (first.join().unwrap(), second.join().unwrap())
    });
    assert_eq!(first.is_ok() as u8 + second.is_ok() as u8, 1, "git gives the branch to one maker: {:?} {:?}", first.as_ref().err(), second.as_ref().err());
    let refused = first.err().or(second.err()).unwrap();
    // Git says the name is taken, or, where both reached the ref at once, that the other holds its lock.
    assert!(refused.contains("already exists") || refused.contains(".lock"), "the other is told that the name is taken: {refused}");
    assert_eq!(branches(&top, "cursio"), ["cursio/same"], "the branch of the one that made it is not taken away by the other");
    let entries = list(&top).unwrap();
    assert_eq!(entries.len(), 2, "one Worktree, on that branch");
    assert_eq!(entries[1].branch.as_deref(), Some("cursio/same"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_branch_that_this_call_made_for_a_folder_that_then_could_not_be_made_is_taken_away_and_the_folder_is_left() {
    let Some((dir, top)) = repository("late") else { return };
    let planned = plan(&look(&top).unwrap(), "fix-the-build", None, &Options::default()).unwrap();
    // A folder with work in it is there where the Worktree was to be, though the plan found none: git makes the branch and then refuses the folder.
    fs::create_dir_all(&planned.path).unwrap();
    fs::write(planned.path.join("mine.txt"), "mine\n").unwrap();
    let said = create(&planned).err().expect("git refuses a folder that has something in it");
    assert!(said.starts_with("cannot make a worktree of the project: ") && said.contains("already exists"), "{said}");
    assert!(branches(&top, "cursio").is_empty(), "the branch that was made for it is taken away: {:?}", branches(&top, "cursio"));
    assert_eq!(fs::read_to_string(planned.path.join("mine.txt")).unwrap(), "mine\n", "what was there is as it was");
    assert_eq!(list(&top).unwrap().len(), 1);

    // The folder goes, and the name is as free as it was.
    fs::remove_dir_all(&planned.path).unwrap();
    let again = plan(&look(&top).unwrap(), "fix-the-build", None, &Options::default()).unwrap();
    assert_eq!(make_files(&again).unwrap().branch, "cursio/fix-the-build");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_branch_is_kept_that_has_moved_on_or_that_a_folder_has_checked_out_and_one_that_is_unused_goes() {
    let Some((dir, top)) = repository("guards") else { return };
    let first = git_ok(&top, &["rev-parse", "HEAD"]);
    git_ok(&top, &["branch", "cursio/unused", &first]);
    drop_unused_branch(&top, &Branched { name: "cursio/unused".to_string(), at: first.clone() });
    assert!(branches(&top, "cursio").is_empty(), "made, at its commit, in no folder: it goes");

    // It was made at `first`, and is at the next commit now: somebody's commit or move, and it stays, as it is.
    git_ok(&top, &["branch", "cursio/moved", &first]);
    let second = commit(&top, "second");
    git_ok(&top, &["branch", "-f", "cursio/moved", &second]);
    drop_unused_branch(&top, &Branched { name: "cursio/moved".to_string(), at: first.clone() });
    assert_eq!(branches(&top, "cursio"), ["cursio/moved"]);
    assert_eq!(git_ok(&top, &["rev-parse", "cursio/moved"]), second);

    // A folder has it checked out, at the commit that it was made at: it stays.
    git_ok(&top, &["branch", "cursio/busy", &second]);
    let folder = dir.join("busy");
    git_ok(&top, &["worktree", "add", "-q", "--", &folder.to_string_lossy(), "cursio/busy"]);
    drop_unused_branch(&top, &Branched { name: "cursio/busy".to_string(), at: second.clone() });
    assert_eq!(branches(&top, "cursio"), ["cursio/busy", "cursio/moved"]);
    assert_eq!(git_ok(&folder, &["symbolic-ref", "--short", "HEAD"]), "cursio/busy", "the folder is still on it");
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_worktree_that_git_made_whole_and_then_failed_on_in_a_hook_keeps_its_branch() {
    let Some((dir, top)) = repository("hook") else { return };
    let hook = top.join(".git/hooks/post-checkout");
    fs::write(&hook, "#!/bin/sh\nexit 1\n").unwrap();
    crate::os_fs::set_mode(&hook, 0o755).unwrap();
    let planned = plan(&look(&top).unwrap(), "hooked", None, &Options::default()).unwrap();
    // Git says no to the hook that fails (or yes, on a git that does not): either way the folder is whole and on its branch, and a branch that a folder has is not taken away.
    let _ = create(&planned);
    assert!(planned.path.join("file.txt").is_file(), "the folder is whole");
    assert_eq!(branches(&top, "cursio"), ["cursio/hooked"]);
    assert_eq!(git_ok(&planned.path, &["symbolic-ref", "--short", "HEAD"]), "cursio/hooked");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_file_in_the_way_stops_a_task_on_a_branch_that_is_there_or_the_remote_s_before_a_branch_is_made() {
    let Some((dir, top, holder)) = with_a_file_in_the_way("onbranch") else { return };
    git_ok(&top, &["branch", "feature/room"]);
    // `feature/x` is only the remote's: a branch of that name would be made here, where the remote's is (the remote is no server: its branch is written as git leaves it after a fetch).
    git_ok(&top, &["branch", "feature/x"]);
    let theirs = git_ok(&top, &["rev-parse", "feature/x"]);
    git_ok(&top, &["remote", "add", "origin", &top.with_file_name("origin.git").to_string_lossy()]);
    git_ok(&top, &["update-ref", "refs/remotes/origin/feature/x", &theirs]);
    git_ok(&top, &["branch", "-q", "-D", "feature/x"]);
    let project = look(&top).unwrap();
    let on_one_that_is_there = plan_on(&project, "room", "feature/room", None, &Options::default()).unwrap();
    assert_eq!(on_one_that_is_there.start, Start::Existing);
    let on_the_remotes = plan_on(&project, "ex", "feature/x", None, &Options::default()).unwrap();
    assert_eq!(on_the_remotes.start, Start::Remote);
    for planned in [&on_one_that_is_there, &on_the_remotes] {
        let said = create(planned).err().expect("a file where the folders are to be made");
        assert!(said.ends_with(" is not a folder") && said.contains("app-worktrees"), "{said}");
    }
    assert_eq!(branches(&top, "feature"), ["feature/room"], "the branch that was there is as it was, and the remote's is not made here");
    assert!(holder.is_file() && list(&top).unwrap().len() == 1, "the file is as it was, and no Worktree is listed");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn what_stands_where_the_folders_are_to_be_made_is_told_from_a_folder_that_is_there_or_is_not_yet() {
    let dir = std::env::temp_dir().join(format!("cursio-worktree-failed-add-way-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let dir = crate::os_fs::canonical(&dir).unwrap();
    // Nothing is made, whatever is below a folder that is there: no fault.
    assert_eq!(stands_in_the_way(&dir.join("holder").join("task")), None);
    assert_eq!(stands_in_the_way(&dir.join("a").join("b").join("c")), None);
    // A file in the place of the holder, or higher up, is told with its own path, as the first thing that is there.
    fs::write(dir.join("holder"), "x").unwrap();
    assert_eq!(stands_in_the_way(&dir.join("holder").join("task")), Some(dir.join("holder")));
    assert_eq!(stands_in_the_way(&dir.join("holder").join("deeper").join("task")), Some(dir.join("holder")));
    // The folder of the Worktree itself is not looked at: a name that is taken is told by the plan, and by git.
    assert_eq!(stands_in_the_way(&dir.join("holder")), None);
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        // A link to a folder is a folder, and a link that leads nowhere, or to a file, is not.
        fs::create_dir_all(dir.join("real")).unwrap();
        symlink(dir.join("real"), dir.join("to-folder")).unwrap();
        symlink(dir.join("missing"), dir.join("to-nothing")).unwrap();
        symlink(dir.join("holder"), dir.join("to-file")).unwrap();
        assert_eq!(stands_in_the_way(&dir.join("to-folder").join("task")), None);
        assert_eq!(stands_in_the_way(&dir.join("to-nothing").join("task")), Some(dir.join("to-nothing")));
        assert_eq!(stands_in_the_way(&dir.join("to-file").join("task")), Some(dir.join("to-file")));
    }
    let _ = fs::remove_dir_all(&dir);
}

/// `feature/x` as only the remote has it (the remote is no server: its branch is written as git leaves it after a fetch), and the commit it is at.
fn remote_only(top: &Path) -> String {
    git_ok(top, &["branch", "feature/x"]);
    let theirs = git_ok(top, &["rev-parse", "feature/x"]);
    git_ok(top, &["remote", "add", "origin", &top.with_file_name("origin.git").to_string_lossy()]);
    git_ok(top, &["update-ref", "refs/remotes/origin/feature/x", &theirs]);
    git_ok(top, &["branch", "-q", "-D", "feature/x"]);
    theirs
}

#[test]
fn a_task_on_the_remote_s_branch_is_made_once_the_file_is_gone_with_one_branch_that_follows_the_remote() {
    let Some((dir, top, holder)) = with_a_file_in_the_way("remote-made") else { return };
    let theirs = remote_only(&top);
    let planned = plan_on(&look(&top).unwrap(), "ex", "feature/x", None, &Options::default()).unwrap();
    assert_eq!(planned.start, Start::Remote);
    // The file is in the way: nothing is made, and the remote's branch is not made here.
    assert!(create(&planned).is_err());
    assert!(branches(&top, "feature").is_empty(), "no branch of the remote's name was made by the refusal");
    // The same plan, with the file gone: the Worktree is made on a branch that is made here at the remote's commit, follows the remote, and is the only one.
    fs::remove_file(&holder).unwrap();
    let made = create(&planned).expect("the Worktree is made once nothing stands in the way");
    assert_eq!(branches(&top, "feature"), ["feature/x"]);
    assert_eq!(git_ok(&made.path, &["symbolic-ref", "--short", "HEAD"]), "feature/x");
    assert_eq!(git_ok(&top, &["rev-parse", "feature/x"]), theirs, "at the remote's commit");
    assert_eq!(git_ok(&top, &["config", "branch.feature/x.remote"]), "origin", "and it follows the remote");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_branch_of_the_remote_s_name_that_somebody_made_after_the_plan_is_kept_and_no_worktree_is_made() {
    let Some((dir, top)) = repository("remote-race") else { return };
    let theirs = remote_only(&top);
    let planned = plan_on(&look(&top).unwrap(), "ex", "feature/x", None, &Options::default()).unwrap();
    assert_eq!(planned.start, Start::Remote);
    // Somebody makes the branch of that name, at the same commit, after the plan: git says no to the name, and the branch is theirs, as it was.
    git_ok(&top, &["branch", "feature/x", &theirs]);
    assert!(create(&planned).is_err(), "the name is taken");
    assert_eq!(branches(&top, "feature"), ["feature/x"], "their branch is still there");
    assert_eq!(git_ok(&top, &["rev-parse", "feature/x"]), theirs, "and where it was");
    assert!(!planned.path.exists() && list(&top).unwrap().len() == 1, "no Worktree was made");
    let _ = fs::remove_dir_all(&dir);
}
