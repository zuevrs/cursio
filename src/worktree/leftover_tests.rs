//! A Worktree that git made whole and then stopped on, because a hook of the project failed after the folder was made (`halt::make_files_leaving`, `halt::resume`). It is the one that was being
//! made, so a Retry goes on in it and does not make a second Worktree on a second branch, and it goes on only where the folder stands as it was left. Whatever a person has done to it since is
//! theirs: it is never written over or removed, and the making then starts afresh. Real git and a hook that is a few lines of `sh`, in folders of the test's own; a test that finds no git, or a
//! git that does not stop on a hook that fails, says SKIPPED.

use super::halt::{make_files_leaving, resume};
use super::own_command_tests::{git_ok, project};
use super::*;

/// How many lines a record file holds: each run of the hook adds one.
fn runs(record: &Path) -> usize {
    fs::read_to_string(record).map_or(0, |text| text.lines().count())
}

/// The branches that begin with `under`, by their short names.
fn branches(top: &Path, under: &str) -> Vec<String> {
    git_ok(top, &["for-each-ref", "--format=%(refname:short)", &format!("refs/heads/{under}")]).lines().map(str::to_string).collect()
}

/// Makes the `post-checkout` hook of the project write a line to `record` and fail, as the hook of a tool that is not installed does. The project's own config names the hooks folder, so that
/// whatever the global config of whoever runs the tests says, this is the one that git runs. False where the hook cannot be written (the sandbox of an agent refuses a hooks folder).
fn failing_hook(project: &Project, record: &Path) -> bool {
    let hooks = project.main.join(".git/hooks");
    let hook = hooks.join("post-checkout");
    let written = fs::create_dir_all(&hooks).and_then(|()| fs::write(&hook, format!("#!/bin/sh\necho ran >> \"{}\"\nexit 1\n", record.display())));
    if written.is_err() || crate::os_fs::set_mode(&hook, 0o755).is_err() {
        return false;
    }
    git_ok(&project.main, &["config", "core.hooksPath", &hooks.to_string_lossy()]);
    true
}

/// A project with a file of its own to carry (`.env`) whose hook fails, a plan made in it, and the making of that plan, which git stops on with the Worktree whole: the project, the record
/// of the hook, the plan and why it was not made. None, said as SKIPPED, where the test cannot be run here.
pub(super) fn left_whole(name: &str) -> Option<(crate::testkit::scratch::Scratch, Project, PathBuf, Plan, halt::Unmade)> {
    let (scratch, project) = project(name)?;
    let env = project.top.join(".env");
    fs::write(&env, "A=1\n").unwrap();
    crate::os_fs::set_mode(&env, 0o600).unwrap();
    let project = look(&project.top).unwrap();
    assert_eq!(project.carry, [".env"], "the project has a file to carry");
    let record = scratch.path().join("hook.log");
    if !failing_hook(&project, &record) {
        println!("SKIPPED: {name}: a hook cannot be written here");
        return None;
    }
    let planned = plan(&project, "fix-the-build", None, &Options::default()).unwrap();
    let Err(unmade) = make_files_leaving(&planned, &Stop::default()) else {
        println!("SKIPPED: {name}: this git does not stop on a hook that fails");
        return None;
    };
    Some((scratch, project, record, planned, unmade))
}

#[test]
fn a_worktree_that_git_made_whole_before_a_hook_failed_is_gone_on_in_with_its_files_and_no_second_branch() {
    let Some((_scratch, project, record, planned, unmade)) = left_whole("leftover-go-on") else { return };
    assert!(unmade.why.starts_with("cannot make a worktree of the project: "), "git's refusal is told as it was: {}", unmade.why);
    let left = unmade.left.expect("the Worktree that git made whole is told with the failure");
    assert_eq!(left.plan, planned, "with the plan it was made from");
    assert_eq!(runs(&record), 1, "the hook ran once");
    assert_eq!(branches(&project.main, "cursio"), ["cursio/fix-the-build"], "git made the branch with the folder");
    assert!(read_marker(&git_dir_of(&planned.path).unwrap()).is_none(), "and nobody has marked it as a task yet");
    assert!(!planned.path.join(".env").exists(), "the making stopped before the files of the project were carried to it");

    let made = resume(&left, &Stop::default()).expect("the folder stands as it was left").expect("and is gone on in");
    assert_eq!(made.branch, "cursio/fix-the-build");
    assert_eq!(made.path, crate::os_fs::canonical(&planned.path).unwrap());
    assert_eq!(branches(&project.main, "cursio"), ["cursio/fix-the-build"], "no second branch is made");
    assert_eq!(list(&project.main).unwrap().len(), 2, "and no second Worktree");
    assert_eq!(runs(&record), 1, "git was asked for nothing, and the hook that failed did not run again");
    let marker = read_marker(&git_dir_of(&made.path).unwrap()).expect("it is marked as a task of Cursio's now");
    assert_eq!((marker.name.as_str(), marker.branch.as_str(), marker.adopted), ("fix-the-build", "cursio/fix-the-build", false));
    assert_eq!(list(&project.main).unwrap()[1].origin, Origin::Task);
    assert_eq!(made.carried.copied, [".env"], "the files of the project were carried to it, which the making that stopped had not come to");
    assert_eq!(fs::read_to_string(made.path.join(".env")).unwrap(), "A=1\n");

    // It is a task now, and a press that comes again finds one that is made: nothing is done a second time.
    assert!(resume(&left, &Stop::default()).is_none(), "a Worktree that is marked is no leftover");
    assert_eq!((branches(&project.main, "cursio"), list(&project.main).unwrap().len(), runs(&record)), (vec!["cursio/fix-the-build".to_string()], 2, 1));
}

#[test]
fn a_file_that_a_person_put_in_the_leftover_is_never_written_over_when_it_is_gone_on_in() {
    let Some((_scratch, _project, _record, planned, unmade)) = left_whole("leftover-own-file") else { return };
    let left = unmade.left.expect("told");
    fs::write(planned.path.join(".env"), "MINE=1\n").unwrap();
    let made = resume(&left, &Stop::default()).expect("a file that is not tracked moves nothing that the folder stands on").expect("and the Worktree is gone on in");
    assert_eq!(fs::read_to_string(made.path.join(".env")).unwrap(), "MINE=1\n", "their file is as they left it");
    assert!(made.carried.copied.is_empty() && made.carried.skipped.iter().any(|(name, _)| name == ".env"), "it is told as not copied: {:?}", made.carried);
    assert!(read_marker(&git_dir_of(&made.path).unwrap()).unwrap().copied.is_empty(), "and it is not recorded as a copy of the project's, but is theirs");
}

#[test]
fn a_leftover_that_is_not_as_it_was_left_is_not_gone_on_in_and_nothing_of_it_is_touched() {
    for label in ["a commit was made in it", "it was switched to another branch", "its folder was removed", "it was marked as a task"] {
        let Some((_scratch, project, record, planned, unmade)) = left_whole(&format!("leftover-{}", label.replace(' ', "-"))) else { return };
        let left = unmade.left.expect("told");
        let admin = git_dir_of(&planned.path).unwrap();
        match label {
            "a commit was made in it" => {
                fs::write(planned.path.join("mine.txt"), "mine\n").unwrap();
                git_ok(&planned.path, &["add", "."]);
                git_ok(&planned.path, &["commit", "-q", "-m", "mine"]);
            }
            "it was switched to another branch" => {
                git_ok(&planned.path, &["switch", "-q", "-c", "elsewhere"]);
            }
            "its folder was removed" => fs::remove_dir_all(&planned.path).unwrap(),
            _ => write_marker(&admin, &Marker { name: "theirs".to_string(), ..Marker::default() }).unwrap(),
        }
        assert!(resume(&left, &Stop::default()).is_none(), "{label}: it is not gone on in");
        assert_eq!(branches(&project.main, "cursio"), ["cursio/fix-the-build"], "{label}: the branch is where it was, and no other was made");
        assert_eq!(runs(&record), 1, "{label}: the hook did not run again");
        match label {
            "a commit was made in it" => {
                assert_eq!(git_ok(&project.main, &["log", "-1", "--format=%s", "cursio/fix-the-build"]), "mine", "{label}: their commit is on the branch");
                assert!(planned.path.join("mine.txt").is_file(), "{label}: and their file is there");
            }
            "it was switched to another branch" => assert_eq!(git_ok(&planned.path, &["symbolic-ref", "--short", "HEAD"]), "elsewhere", "{label}"),
            "its folder was removed" => assert!(!planned.path.exists(), "{label}: it is not made again"),
            _ => assert_eq!(read_marker(&admin).unwrap().name, "theirs", "{label}: their mark is not written over"),
        }
    }
}

#[test]
fn a_leftover_is_never_gone_on_in_through_another_project() {
    let Some((_scratch, _project, record, planned, unmade)) = left_whole("leftover-its-project") else { return };
    let left = unmade.left.expect("told");
    // The leftover is asked of another project: git lists no folder like it there, and what is there is not touched.
    let Some((_other_scratch, other)) = another_project("leftover-the-other-project") else { return };
    let mut foreign = left.clone();
    foreign.plan.project = other;
    assert!(resume(&foreign, &Stop::default()).is_none(), "another project's Worktrees are no place for it");
    assert!(read_marker(&git_dir_of(&planned.path).unwrap()).is_none() && !planned.path.join(".env").exists(), "nothing was put in it");
    // Asked of its own project it is gone on in: it was the project that was wrong, not the Worktree.
    assert!(resume(&left, &Stop::default()).is_some_and(|made| made.is_ok()));
    assert_eq!(runs(&record), 1);
}

/// A second project, with no hook, for a test that asks one project of another's Worktree.
fn another_project(name: &str) -> Option<(crate::testkit::scratch::Scratch, Project)> {
    project(name)
}

#[test]
fn a_cancel_that_came_before_the_retry_goes_on_leaves_the_leftover_as_it_is() {
    let Some((_scratch, project, record, planned, unmade)) = left_whole("leftover-cancel") else { return };
    let left = unmade.left.expect("told");
    let stop = Stop::default();
    stop.ask();
    let said = resume(&left, &stop).expect("it stands as it was left").err().expect("a stop that was asked for is the last word");
    assert_eq!(said.why, STOPPED_FIRST);
    assert!(read_marker(&git_dir_of(&planned.path).unwrap()).is_none() && !planned.path.join(".env").exists(), "nothing was done to it");
    assert_eq!((branches(&project.main, "cursio"), runs(&record)), (vec!["cursio/fix-the-build".to_string()], 1));
    // A press that comes later still finds it as it was.
    assert!(resume(&left, &Stop::default()).is_some_and(|made| made.is_ok()), "the Worktree is still the leftover");
}

#[test]
fn a_worktree_that_stood_at_the_folder_before_git_was_asked_is_never_told_as_the_leftover() {
    let Some((_scratch, project)) = project("leftover-theirs") else { return };
    let planned = plan(&project, "fix-the-build", None, &Options::default()).unwrap();
    // Another making of the same name got there first: its branch and its Worktree, whole, and not yet marked as a task.
    git_ok(&project.main, &["branch", "cursio/fix-the-build", &planned.base_commit]);
    git_ok(&project.main, &["worktree", "add", "-q", "--", &planned.path.to_string_lossy(), "cursio/fix-the-build"]);
    let unmade = make_files_leaving(&planned, &Stop::default()).err().expect("the name is taken, and the Worktree is refused");
    assert!(unmade.why.contains("already exists"), "{}", unmade.why);
    assert!(unmade.left.is_none(), "it is theirs: it is not told as the one that was being made, and no Retry goes on in it");
    assert!(read_marker(&git_dir_of(&planned.path).unwrap()).is_none(), "and it was not marked");
    assert_eq!((branches(&project.main, "cursio"), list(&project.main).unwrap().len()), (vec!["cursio/fix-the-build".to_string()], 2), "nothing was made, and nothing was taken");
}

#[test]
fn a_making_that_ends_well_or_is_refused_before_git_is_asked_tells_no_leftover() {
    let Some((_scratch, ready)) = project("leftover-control-well") else { return };
    let planned = plan(&ready, "fine", None, &Options::default()).unwrap();
    let made = make_files_leaving(&planned, &Stop::default()).expect("a project with no hook is made");
    assert_eq!(made.branch, "cursio/fine");
    assert_eq!(read_marker(&git_dir_of(&made.path).unwrap()).map(|marker| marker.name), Some("fine".to_string()), "marked as a task, as a making has always been");
    assert_eq!((branches(&ready.main, "cursio"), list(&ready.main).unwrap().len()), (vec!["cursio/fine".to_string()], 2));

    // A file where the folder for the Worktrees is to be made is said before git is asked: nothing is made, so there is nothing to go on in.
    let Some((_other, blocked)) = project("leftover-control-refused") else { return };
    let holder = holder(&blocked.main, None).unwrap();
    fs::write(&holder, "not a folder\n").unwrap();
    let planned = plan(&blocked, "fix-the-build", None, &Options::default()).unwrap();
    let unmade = make_files_leaving(&planned, &Stop::default()).err().expect("a file stands where the folders are to be made");
    assert!(unmade.why.ends_with(" is not a folder") && unmade.left.is_none(), "{} {:?}", unmade.why, unmade.left);
    assert!(branches(&blocked.main, "cursio").is_empty() && holder.is_file(), "no branch was made and the file is as it was");
}
