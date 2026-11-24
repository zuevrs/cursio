//! The command that the person gave for a Worktree: the one that runs in a new Worktree once it is made (`worktree_made_command`) and the one that runs in a Worktree just before it is
//! taken away (`worktree_removed_command`). Both are run as the project's setup is (`run_own`): in the folder, in the shell of the setup, with their words in a log. These run a real git
//! and a real shell, and a command only writes the word `ran` to a file, which `sh`, PowerShell and cmd all say in one way; a test that finds no git says SKIPPED.
//!
//! What a line of a setup or of a command is on Windows: a line of PowerShell (of cmd where the computer has no PowerShell), which reads `>` as a redirection only where it stands as a
//! word of its own. `echo ran>file` is `echo` given the word `ran>file` and writes nothing (the command still ends well), so every command here has a space before its `>`; `sh` and cmd read that the same.

use super::*;
use crate::testkit::scratch::Scratch;

/// A git of the test's own: none of the settings of whoever runs the tests are read.
fn git_of(dir: &Path, args: &[&str]) -> std::process::Output {
    let mut command = Command::new(disk::git().expect("git"));
    command.arg("-C").arg(dir).args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "init.defaultBranch=main"]).args(args);
    crate::testkit::git::hermetic(&mut command).output().unwrap()
}

fn git_ok(dir: &Path, args: &[&str]) -> String {
    let said = git_of(dir, args);
    assert!(said.status.success(), "{args:?}: {}", String::from_utf8_lossy(&said.stderr));
    String::from_utf8_lossy(&said.stdout).trim().to_string()
}

/// A project `app` of one commit, in a folder of the test's own: its tasks are made beside it, in that folder (`<folder>/app-worktrees/<name>`), and the folder is where a command
/// that is told to write two folders up from a task writes. Where there is no git, or it is refused its hooks folder (the sandbox of an agent), the test is told so, as `SKIPPED`.
fn project(name: &str) -> Option<(Scratch, Project)> {
    if disk::git().is_none() {
        println!("SKIPPED: {name}: there is no git here");
        return None;
    }
    // A shell that reads nothing of whoever runs the tests (a Windows one is the one the computer has).
    #[cfg(unix)]
    TEST_SHELL.with(|shell| *shell.borrow_mut() = Some(PathBuf::from("/bin/sh")));
    let scratch = Scratch::new(&format!("own-command-{name}"));
    let top = scratch.create().join("app");
    fs::create_dir_all(&top).unwrap();
    fs::write(top.join("file.txt"), "hello\n").unwrap();
    let init = git_of(&top, &["init", "-q"]);
    if !init.status.success() {
        let said = String::from_utf8_lossy(&init.stderr);
        if said.contains(".git/hooks") && said.contains("Operation not permitted") {
            println!("SKIPPED: {name}: git is refused its hooks folder here (Operation not permitted)");
            return None;
        }
        panic!("init: {said}");
    }
    git_ok(&top, &["config", "core.autocrlf", "false"]);
    git_ok(&top, &["add", "."]);
    git_ok(&top, &["commit", "-q", "-m", "first"]);
    let project = look(&crate::os_fs::canonical(&top).unwrap()).unwrap();
    Some((scratch, project))
}

/// A task called `name`, planned and made (its files; no command of any kind has run).
fn a_task(project: &Project, name: &str) -> (Plan, Made) {
    let planned = plan(project, name, None, &Options::default()).unwrap();
    let made = make_files(&planned).unwrap();
    (planned, made)
}

/// A command that writes the word `ran` to `file`: said in one way by `sh`, PowerShell and cmd. The blank before the `>` is what makes it a redirection to Windows PowerShell: it
/// reads `ran>` as a word of its own.
fn writes(file: &Path) -> String {
    format!("echo ran > \"{}\"", file.display())
}

/// What a file says as its letters and digits alone: a shell may write it as UTF-16 with a mark in front and the end of line of its system.
fn letters(file: &Path) -> String {
    fs::read(file).map(|bytes| bytes.iter().filter(|byte| byte.is_ascii_alphanumeric()).map(|byte| char::from(*byte)).collect()).unwrap_or_default()
}

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| word.to_string()).collect()
}

#[test]
fn the_command_runs_in_the_new_folder_after_the_projects_setup_and_both_are_told() {
    let Some((_scratch, mut project)) = project("made") else { return };
    project.setup = Some("echo first > order.txt".to_string());
    let (planned, files) = a_task(&project, "fix");
    let made = make_setup_with(&planned, files, Some("echo second >> order.txt"), &Stop::default());
    assert!(matches!(made.setup, Setup::Done { .. }), "{:?}", made.setup);
    assert!(matches!(&made.own, Setup::Done { command, .. } if command == "echo second >> order.txt"), "{:?}", made.own);
    // It ran in the new folder, and after the setup: the one file holds the setup's word, then its own.
    assert_eq!(letters(&made.path.join("order.txt")), "firstsecond");
}

#[test]
fn a_setup_that_failed_does_not_keep_the_command_from_running_and_a_command_that_failed_leaves_the_task_made() {
    let Some((scratch, mut project)) = project("made-fails") else { return };
    project.setup = Some("exit 3".to_string());
    let marker = scratch.path().join("ran.txt");
    let (planned, files) = a_task(&project, "fix");
    let made = make_setup_with(&planned, files, Some(&writes(&marker)), &Stop::default());
    assert!(matches!(made.setup, Setup::Failed { .. }), "{:?}", made.setup);
    assert!(matches!(made.own, Setup::Done { .. }) && marker.is_file(), "what the person asked to run in the folder is theirs, whatever the setup came to: {:?}", made.own);
    // The other way: the setup is well, and the command ends with a status that is not zero.
    project.setup = None;
    let (planned, files) = a_task(&project, "again");
    let made = make_setup_with(&planned, files, Some("exit 3"), &Stop::default());
    match &made.own {
        Setup::Failed { command, why, log } => {
            assert_eq!(command, "exit 3");
            assert!(!why.is_empty() && log.is_file(), "it says why, and where what it said is: {why:?} {}", log.display());
        }
        other => panic!("a command that ends with 3 failed: {other:?}"),
    }
    assert_eq!(made.setup, Setup::Nothing);
    assert!(made.path.is_dir(), "the task is made and kept: {made:?}");
}

#[test]
fn a_making_that_was_asked_to_stop_runs_no_command_and_none_given_leaves_the_setup_as_it_was() {
    let Some((scratch, mut project)) = project("made-stop") else { return };
    let (marker, setup_marker) = (scratch.path().join("ran.txt"), scratch.path().join("setup.txt"));
    project.setup = Some(writes(&setup_marker));
    let (planned, files) = a_task(&project, "stopped");
    let stop = Stop::default();
    stop.ask();
    let made = make_setup_with(&planned, files, Some(&writes(&marker)), &stop);
    assert_eq!((made.setup, made.own), (Setup::Nothing, Setup::Nothing));
    assert!(!marker.exists() && !setup_marker.exists(), "neither ran once the making was asked to stop");
    // No command given: the setup runs, as it did, by either way in, and `own` says nothing was run.
    for (name, through) in [("plain", false), ("with", true)] {
        let (planned, files) = a_task(&project, name);
        let made = if through { make_setup_with(&planned, files, None, &Stop::default()) } else { make_setup_unless(&planned, files, &Stop::default()) };
        assert!(matches!(made.setup, Setup::Done { .. }), "{name}: {:?}", made.setup);
        assert_eq!(made.own, Setup::Nothing, "{name}");
    }
    assert!(setup_marker.is_file() && !marker.exists());
}

#[test]
fn what_the_command_said_is_kept_in_the_temp_folder_and_not_in_gits_folder_for_the_task() {
    let Some((_scratch, project)) = project("made-log") else { return };
    let (planned, files) = a_task(&project, "fix");
    let made = make_setup_with(&planned, files, Some("echo told"), &Stop::default());
    let Setup::Done { log, .. } = &made.own else { panic!("the command ended well: {:?}", made.own) };
    let admin = git_dir_of(&made.path).expect("git keeps a folder for the task");
    assert!(!log.starts_with(&admin), "{} is in git's folder for the task, which goes with the task", log.display());
    assert!(fs::read_to_string(log).unwrap_or_default().contains("told"), "the words of the command are in its log");
}

#[test]
fn a_command_runs_in_the_folder_of_a_task_just_before_it_goes_and_what_it_came_to_is_told_with_a_log_that_stays() {
    let Some((scratch, project)) = project("removed") else { return };
    let (_, files) = a_task(&project, "fix");
    // Two folders up from the task is the folder of the test, where `app` and `app-worktrees` stand: a file that is written there from the task's own folder says where the command was.
    let up = if cfg!(windows) { r"..\..\ran.txt" } else { "../../ran.txt" };
    let done = archive_with(&project.top, &files.path, Mode::Remove, Some(&format!("echo ran > {up}"))).unwrap();
    assert!(done.removed && done.kept.is_none(), "{done:?}");
    assert!(!files.path.exists(), "the folder is gone");
    assert!(scratch.path().join("ran.txt").is_file(), "it ran in the folder of the task, while the folder was there");
    assert!(matches!(&done.before, Setup::Done { .. }), "{:?}", done.before);
    // What a command says of a removal is there afterwards: its log is not in the folder that went.
    let (_, files) = a_task(&project, "talks");
    let done = archive_with(&project.top, &files.path, Mode::Remove, Some("echo told")).unwrap();
    let Setup::Done { log, .. } = &done.before else { panic!("the command ended well: {:?}", done.before) };
    assert!(done.removed && !files.path.exists() && log.is_file(), "{done:?}");
    assert!(fs::read_to_string(log).unwrap_or_default().contains("told"));
}

#[test]
fn a_task_that_is_kept_is_not_asked_of_the_command() {
    let Some((scratch, project)) = project("kept") else { return };
    let (_, files) = a_task(&project, "fix");
    let marker = scratch.path().join("ran.txt");
    let command = writes(&marker);
    // Work that would be lost: the task stays, and a command that stops what a task runs or drops what it uses is not run for a task that stays.
    fs::write(files.path.join("file.txt"), "changed\n").unwrap();
    let kept = archive_with(&project.top, &files.path, Mode::Remove, Some(&command)).unwrap();
    assert!(!kept.removed && kept.kept.as_deref().is_some_and(|why| why.starts_with("it has")), "{kept:?}");
    assert_eq!(kept.before, Setup::Nothing);
    assert!(!marker.exists() && files.path.is_dir());
    // A look at what would be done does nothing.
    let looked = archive_with(&project.top, &files.path, Mode::Check, Some(&command)).unwrap();
    assert!(!looked.removed && looked.kept.is_none() && looked.before == Setup::Nothing && !marker.exists(), "{looked:?}");
    // A task that is locked stays whatever is said, and is not asked of it either.
    git_ok(&project.top, &["worktree", "lock", "--reason", "test", &files.path.to_string_lossy()]);
    let locked = archive_with(&project.top, &files.path, Mode::Force, Some(&command)).unwrap();
    assert!(!locked.removed && locked.kept.as_deref() == Some("it is locked: unlock it with git first") && locked.before == Setup::Nothing && !marker.exists(), "{locked:?}");
    git_ok(&project.top, &["worktree", "unlock", &files.path.to_string_lossy()]);
    // Forced, the work goes with it, and the command is run first.
    let forced = archive_with(&project.top, &files.path, Mode::Force, Some(&command)).unwrap();
    assert!(forced.removed && marker.is_file() && matches!(forced.before, Setup::Done { .. }), "{forced:?}");
    assert!(!files.path.exists());
}

#[test]
fn a_command_that_ends_badly_does_not_keep_the_task_and_none_given_runs_nothing() {
    let Some((scratch, project)) = project("removed-fails") else { return };
    let (_, files) = a_task(&project, "fix");
    let done = archive_with(&project.top, &files.path, Mode::Remove, Some("exit 3")).unwrap();
    assert!(done.removed && done.kept.is_none() && !files.path.exists(), "a command that is broken is not what keeps a task: {done:?}");
    match &done.before {
        Setup::Failed { command, why, log } => assert!(command == "exit 3" && !why.is_empty() && log.is_file(), "{command} {why:?} {}", log.display()),
        other => panic!("a command that ends with 3 failed: {other:?}"),
    }
    // No command: `archive` is what it was.
    let (_, files) = a_task(&project, "plain");
    let done = archive(&project.top, &files.path, Mode::Remove).unwrap();
    assert!(done.removed && done.before == Setup::Nothing && !files.path.exists(), "{done:?}");
    assert!(!scratch.path().join("ran.txt").exists());
}

#[test]
fn a_folder_that_is_gone_by_hand_has_nothing_to_run_the_command_in() {
    let Some((scratch, project)) = project("removed-gone") else { return };
    let (_, files) = a_task(&project, "fix");
    fs::remove_dir_all(&files.path).unwrap();
    let marker = scratch.path().join("ran.txt");
    let done = archive_with(&project.top, &files.path, Mode::Remove, Some(&writes(&marker))).unwrap();
    assert!(done.removed && done.before == Setup::Nothing && !marker.exists(), "{done:?}");
}

#[test]
fn the_command_line_runs_the_command_of_the_person_with_setup_and_not_without_it() {
    let Some((_scratch, project)) = project("cli") else { return };
    let repo = project.top.to_string_lossy().into_owned();
    let config = Config { worktree_made_command: Some("echo ran > own.txt".to_string()), ..Config::default() };
    let folder = |name: &str| place(&project.main, name, None).unwrap();
    // As the project's own setup is not run by `cursio worktree new` until `--setup` says so, nothing of the person's is run without it either.
    assert_eq!(new_task_in(&config, &words(&["plain", "--repo", &repo])), Ok(0));
    assert!(folder("plain").is_dir() && !folder("plain").join("own.txt").exists());
    assert_eq!(new_task_in(&config, &words(&["asked", "--setup", "--repo", &repo])), Ok(0));
    assert!(folder("asked").join("own.txt").is_file(), "with `--setup` the command ran in the new folder");
    // A command that fails is a failed run, as a setup that fails is, and the task is made.
    let broken = Config { worktree_made_command: Some("exit 3".to_string()), ..Config::default() };
    assert_eq!(new_task_in(&broken, &words(&["broken", "--setup", "--repo", &repo])), Ok(1));
    assert!(folder("broken").is_dir());
    // With none given, `--setup` is what it was.
    assert_eq!(new_task_in(&Config::default(), &words(&["none", "--setup", "--repo", &repo])), Ok(0));
    assert!(!folder("none").join("own.txt").exists());
}

#[test]
fn the_command_line_runs_the_command_of_the_person_just_before_a_task_goes_as_the_window_does() {
    let Some((scratch, project)) = project("cli-removed") else { return };
    let repo = project.top.to_string_lossy().into_owned();
    let marker = scratch.path().join("ran.txt");
    // The task goes, and the command ran before it did, which is what the window does (`archive_with`).
    let config = Config { worktree_removed_command: Some(writes(&marker)), ..Config::default() };
    let (_, gone) = a_task(&project, "gone");
    assert_eq!(archive_task_in(&config, &words(&["gone", "--repo", &repo])), Ok(0));
    assert!(!gone.path.exists(), "the task went");
    assert_eq!(letters(&marker), "ran", "the command of the person ran, once, before the task went");
    // A command that ends badly does not keep the task, and is a failed run, as a command of a new task that fails is.
    let broken = Config { worktree_removed_command: Some("exit 3".to_string()), ..Config::default() };
    let (_, bad) = a_task(&project, "bad");
    assert_eq!(archive_task_in(&broken, &words(&["bad", "--repo", &repo])), Ok(1));
    assert!(!bad.path.exists(), "a command that is broken is not what keeps a task");
    // With none given, a task goes as it did and nothing is run.
    let (_, plain) = a_task(&project, "plain");
    assert_eq!(archive_task_in(&Config::default(), &words(&["plain", "--repo", &repo])), Ok(0));
    assert!(!plain.path.exists());
    assert_eq!(letters(&marker), "ran", "the one run that there was");
}
