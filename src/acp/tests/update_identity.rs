//! The program that the next Thread of Claude Code is handed to run is the copy that an update changed, or the one that the row says it left (`agent_update_run::in_place`, `cli::own_program_env`). The
//! copies are stand-ins in folders of the test's own (`testkit::fake_update`) and the update is a few lines of shell that the test wrote: no agent, no adapter and no account is started, and the person's
//! environment names nothing of its own here.

use crate::agent_update_run::{in_place, State};
use crate::testkit::fake_update::{self, Computer, Install};
use crate::vendors::VendorId;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The press of `Update` for the agent when these copies stand on the PATH in this order, and what the next Thread is then handed to run: the way that the update came to, and the program.
fn press(installs: &[&Install], before: &str) -> (State, Vec<PathBuf>) {
    let folders: Vec<&Path> = installs.iter().map(|install| install.folder()).collect();
    let dirs: Vec<PathBuf> = folders.iter().map(|folder| folder.to_path_buf()).collect();
    let line = VendorId::Claude.spec().update_line.expect("Claude Code has a line that updates it");
    (in_place(&fake_update::way(&folders, Duration::from_secs(60)), VendorId::Claude, line, &dirs, Some(before)), dirs)
}

/// What a Thread of Claude Code is given as `CLAUDE_CODE_EXECUTABLE` where the person set none: the program that its adapter is to run.
fn handed(dirs: &[PathBuf]) -> Option<PathBuf> {
    let line: Vec<String> = VendorId::Claude.spec().default_acp_command.expect("Claude Code has a line for a Thread").split_whitespace().map(str::to_string).collect();
    let (name, program) = crate::acp::cli::own_program_env(&line, false, &|_: &str| false, dirs)?;
    assert_eq!(name, "CLAUDE_CODE_EXECUTABLE");
    Some(program)
}

fn says(program: &Path, dirs: &[PathBuf]) -> String {
    crate::update_check::agents::read_at(VendorId::Claude, program, dirs).expect("a stand-in copy says its version")
}

fn same(one: &Path, other: &Path) -> bool {
    crate::agents::copies::same_file(one, other)
}

#[test]
fn the_next_thread_runs_the_copy_that_the_update_changed_and_it_says_the_version_that_the_row_said() {
    let computer = Computer::new("identity-in-place");
    let (old, other) = (computer.install("old", "2.1.2"), computer.install("other", "2.1.2"));
    let dirs = [old.folder().to_path_buf(), other.folder().to_path_buf()];
    assert!(same(&handed(&dirs).expect("a copy is found"), old.program()), "before the update the Thread starts the first copy");
    old.on_update("echo 2.1.9 > \"$here/version\"");
    let (came, dirs) = press(&[&old, &other], "2.1.2");
    assert_eq!(came, State::Done { now: "2.1.9".into() });
    let next = handed(&dirs).expect("a copy is found");
    assert!(same(&next, old.program()), "the next Thread starts the copy that was updated");
    assert_eq!(says(&next, &dirs), "2.1.9", "and that program says the version that the row said");
}

#[test]
fn where_the_update_went_to_another_copy_the_next_thread_runs_the_copy_that_the_row_names_as_the_one_that_runs() {
    let computer = Computer::new("identity-alternate");
    let (old, new) = (computer.install("old", "2.1.2"), computer.install("new", "2.1.2"));
    old.on_update(&format!("echo 2.1.9 > \"{}\"", new.folder().join("version").display()));
    let (came, dirs) = press(&[&old, &new], "2.1.2");
    let (still, other) = match came {
        State::Stayed { still, elsewhere: Some(other) } => (still, other),
        came => panic!("the line ended well and the copy that runs stayed: {came:?}"),
    };
    let next = handed(&dirs).expect("a copy is found");
    assert!(same(&next, &other.first), "the row names as the copy that runs the one that the next Thread is given");
    assert!(same(&next, old.program()) && !same(&next, &other.at), "and it is not the copy that the line changed");
    assert_eq!(says(&next, &dirs), still, "it says the version that the row said it stayed on");
    assert_eq!(says(&other.at, &dirs), other.now, "and the other copy says the version that the row named for it");
}

#[test]
fn where_the_update_took_the_program_away_the_next_thread_runs_the_copy_that_the_version_was_read_from() {
    let computer = Computer::new("identity-moved");
    let (old, moved) = (computer.install("old", "2.1.2"), computer.install("moved", "2.1.9"));
    old.on_update("rm \"$here/claude\"");
    let (came, dirs) = press(&[&old, &moved], "2.1.2");
    let now = match came {
        State::Done { now } => now,
        came => panic!("the agent was found on another version: {came:?}"),
    };
    let next = handed(&dirs).expect("a copy is found");
    assert!(same(&next, moved.program()), "the next Thread starts the copy that is left");
    assert_eq!(says(&next, &dirs), now);
}

#[test]
fn an_update_that_a_tab_followed_and_one_that_was_pressed_are_told_by_the_program_that_the_next_thread_is_handed() {
    // The tab's end is one reading of the places, and it is the copy that a Thread is handed that says the version (`read_after_update`); the press says `Done` only for a copy that says it too. So for the
    // same places the two ends agree with each other and with the next Thread, whichever copy the update changed.
    let computer = Computer::new("identity-two-ends");
    let (first, second) = (computer.install("first", "2.1.2"), computer.install("second", "2.1.2"));
    let dirs = [first.folder().to_path_buf(), second.folder().to_path_buf()];
    let read = |before: &str| crate::update_check::agents::read_after_update(VendorId::Claude, &dirs, Some(before), &[]);
    let next = handed(&dirs).expect("a copy is found");
    // A Terminal updated the second copy: the Thread starts the first, and the tab says that nothing took.
    second.says("2.1.9");
    assert_eq!(read("2.1.2"), Ok(says(&next, &dirs)), "the tab is told by the copy that the next Thread is handed");
    assert_eq!(read("2.1.2"), Ok("2.1.2".to_string()));
    // The press changed the first copy: the row says what the next Thread's copy says, and the tab, were it to follow, says the same.
    first.on_update("echo 2.1.9 > \"$here/version\"");
    let (came, dirs) = press(&[&first, &second], "2.1.2");
    assert_eq!(came, State::Done { now: "2.1.9".into() });
    assert_eq!(says(&handed(&dirs).expect("a copy is found"), &dirs), "2.1.9");
    assert_eq!(read("2.1.2"), Ok("2.1.9".to_string()));
}
