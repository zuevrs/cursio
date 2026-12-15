//! The shell that a pane starts with on a Windows (`default_shell`) is asked for by the engine, by the server and by the window (which types a line into a pane in the spelling of its shell), and none of them
//! may wait for a folder of the PATH that does not answer: a share that is gone holds a plain walk of the folders for half a minute. PowerShell 7 is read from the kept answer of the folders, a program that
//! nobody has asked about is waited for a moment, once, and folders that have not answered leave the shell that is there for sure. The folders that do not answer are a question that sleeps for seconds.

use super::default_shell_within;
use crate::testkit::agents::kept_programs::stand_in::{DeadFolder, HELD_FOR};
use crate::testkit::programs_first::{asked_by_this_thread, with};
use crate::testkit::scratch::Scratch;
use crate::testkit::slack_below;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// How long the code is told to wait for the folders: a moment, which is the code's own.
const MOMENT: Duration = Duration::from_millis(300);

/// A Windows PowerShell that is a file and a `cmd` that need not be one, so that the choice is the code's and not what this PC has.
fn windows_files(place: &Scratch) -> (PathBuf, PathBuf) {
    let powershell = place.create().join("powershell.exe");
    std::fs::write(&powershell, b"").expect("a file for Windows PowerShell");
    (powershell, place.join("cmd.exe"))
}

#[test]
fn the_shell_of_a_pane_walks_no_folder_of_the_path_on_its_own_thread_and_is_not_held_by_folders_that_do_not_answer() {
    let place = Scratch::new("default-shell-asked-dead-folder");
    let (powershell, cmd) = windows_files(&place);
    // The folders of the PATH hold their question for seconds, as a share that is gone does.
    let _dead = DeadFolder::in_path();
    let before = asked_by_this_thread();
    let began = Instant::now();
    let shells: Vec<PathBuf> = (0..20).map(|_| default_shell_within(MOMENT, powershell.clone(), cmd.clone())).collect();
    let took = began.elapsed();
    assert!(took < slack_below(Duration::from_secs(2), HELD_FOR), "twenty asks waited {took:?} for folders that hold their question for {HELD_FOR:?}");
    assert_eq!(asked_by_this_thread(), before, "the folders of the PATH were walked on the thread that asks for the shell");
    assert!(shells.iter().all(|shell| *shell == powershell), "PowerShell 7 is not known to be there, and the shell that is there for sure stands in: {shells:?}");
    // With no file for Windows PowerShell either, it is the one that is always there.
    let nowhere = place.join("no-powershell").join("powershell.exe");
    assert_eq!(default_shell_within(MOMENT, nowhere, cmd.clone()), cmd);
}

#[test]
fn the_shell_of_a_pane_is_the_powershell_7_that_the_folders_have() {
    let place = Scratch::new("default-shell-asked-found");
    let (powershell, cmd) = windows_files(&place);
    let seven = with(&["pwsh"]);
    let got = default_shell_within(MOMENT, powershell, cmd);
    assert_eq!(got.parent(), Some(seven.folder()), "PowerShell 7 is the shell where the folders have it: {got:?}");
    assert_eq!(got.file_stem().and_then(|stem| stem.to_str()), Some("pwsh"), "{got:?}");
}
