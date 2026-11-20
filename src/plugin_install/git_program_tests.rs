//! Which `git` the plugin installer starts, and the PATH that git itself is given (fix114 q1, a door that fix107 s7 left).
//!
//! The installer clones into a folder it makes and runs git there. A git that no folder of the usual places had was started as the
//! bare name `git`, which the system looks up on the PATH of whatever started Cursio: a folder of it that is not named from the root
//! (`.`, `bin`) is a folder of the child's own place, and a file called `git` there would run. Now the git is the one that
//! `disk::git` found, run by its way from the root, and where none is found nothing is run. The stand-ins here are programs of the
//! test's own folder (a shell script on a Unix, a batch file on Windows, which is what the program of a package manager is there); no real git is started and no environment variable is set.

use super::*;
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::testkit::stage;

const WITHIN: Duration = Duration::from_secs(30);

/// A program called `git` that leaves a file named `mark` behind it and prints the PATH it was given, or `none` where it was given
/// none (`printenv` by its way, since a shell makes up a PATH of its own for itself when it has none).
#[cfg(unix)]
fn stand_in_git(folder: &Path, mark: &Path) -> PathBuf {
    stage::executable(&folder.join("git"), format!("#!/bin/sh\necho started > '{}'\n/usr/bin/printenv PATH || printf none\n", mark.display()))
}

/// The same on Windows, as a batch file: `if defined` is what tells a PATH that was given from one that was not (the system makes none up for a child that has none).
#[cfg(windows)]
fn stand_in_git(folder: &Path, mark: &Path) -> PathBuf {
    let program = folder.join("git.cmd");
    let text = format!("@echo off\r\necho started> \"{}\"\r\nif defined PATH goto given\r\necho none\r\ngoto :eof\r\n:given\r\necho %PATH%\r\n", mark.display());
    std::fs::write(&program, text).unwrap();
    program
}

#[test]
fn when_no_git_is_found_nothing_is_started_and_a_git_of_the_path_is_not_looked_for() {
    let scratch = Scratch::new("git-door-none");
    let folder = scratch.create();
    let mark = folder.join("started");
    stand_in_git(folder, &mark);
    // The planted program sits in a folder that is named from the root and is on the PATH it is given.
    let told = run_git_with(None, Some(folder.as_os_str().to_owned()), &["--version"], Some(folder), WITHIN);
    assert_eq!(told, Err(crate::disk::GIT_NOT_INSTALLED.to_string()), "git was not found, so the words say so and nothing runs");
    assert!(!mark.exists(), "a program called git on the PATH was started although no git was found");
}

#[test]
fn a_git_in_the_folder_it_runs_in_is_not_found_by_a_dot_in_the_path() {
    let scratch = Scratch::new("git-door-dot");
    let project = scratch.create();
    let mark = project.join("started");
    stand_in_git(project, &mark);
    // What a cloned repository does: a file called git at its top, and a PATH that has a `.` in it.
    let told = run_git_with(None, Some(".".into()), &["--version"], Some(project), WITHIN);
    assert!(told.is_err(), "no git was found: {told:?}");
    assert!(!mark.exists(), "the program in the project's own folder was started through a relative entry of the PATH");
}

#[test]
fn the_git_that_was_found_is_run_by_its_way_whatever_the_path_holds() {
    let scratch = Scratch::new("git-door-found");
    let root = scratch.create();
    let (real, planted) = (root.join("real"), root.join("planted"));
    std::fs::create_dir_all(&real).unwrap();
    std::fs::create_dir_all(&planted).unwrap();
    let (real_mark, planted_mark) = (root.join("real-started"), root.join("planted-started"));
    let git = stand_in_git(&real, &real_mark);
    stand_in_git(&planted, &planted_mark);
    run_git_with(Some(git), Some(planted.as_os_str().to_owned()), &["--version"], Some(root), WITHIN).unwrap();
    assert!(real_mark.exists(), "the git that was found did not run");
    assert!(!planted_mark.exists(), "a git of the PATH ran in its place");
}

#[test]
fn the_path_that_git_is_given_has_the_folders_named_from_the_root_only() {
    let scratch = Scratch::new("git-door-path");
    let folder = scratch.create();
    let git = stand_in_git(folder, &folder.join("started"));
    // A relative entry, an empty one, a `.`, and on Windows an entry that has a root and no drive (`\Windows`) are dropped; the ones named from the root (from a drive) stay, in their order.
    let (path, kept) = if cfg!(windows) {
        (r"bin;C:\Windows;;.;D:\tools;node_modules\.bin;\Windows", r"C:\Windows;D:\tools")
    } else {
        ("bin:/usr/bin::.:/opt/homebrew/bin:node_modules/.bin", "/usr/bin:/opt/homebrew/bin")
    };
    let told = run_git_with(Some(git), Some(path.into()), &["--version"], Some(folder), WITHIN).unwrap();
    assert_eq!(told.trim(), kept, "git starts programs by name (ssh, a helper) and a relative folder is the project's own");
}

#[test]
fn a_process_with_no_path_gives_git_no_path_made_up() {
    let scratch = Scratch::new("git-door-nopath");
    let folder = scratch.create();
    let git = stand_in_git(folder, &folder.join("started"));
    let told = run_git_with(Some(git), None, &["--version"], Some(folder), WITHIN).unwrap();
    assert_eq!(told.trim(), "none", "no PATH is made up for it");
}
