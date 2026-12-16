//! `schedule history` and `schedule list` read the history of runs. A history with no run in it is no runs yet; one that is there and that the disk will not give (another program has it, it is a folder, it is
//! too large) is told as that, in the disk's own words and not in the system's, and is never answered as `no runs yet` or `[]`. Every file is in a folder of the test's own.

use super::*;

fn file(name: &str) -> std::path::PathBuf {
    crate::testkit::scratch::fresh(&format!("schedule-cmd-{name}")).join("schedule-history.jsonl")
}

#[test]
fn a_history_with_no_run_is_empty_and_one_that_cannot_be_read_is_told_as_that() {
    let path = file("unread");
    assert_eq!(history_in(&path), Ok(Vec::new()), "no file is no runs yet");
    std::fs::write(&path, "").unwrap();
    assert_eq!(history_in(&path), Ok(Vec::new()), "and so is an empty file");
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    let said = history_in(&path).unwrap_err();
    assert!(said.starts_with("the history of runs (") && said.contains(&path.display().to_string()), "it says which file: {said}");
    assert!(said.contains(") could not be read: ") && said.contains("folder"), "it says why: {said}");
    assert!(!said.contains("os error"), "the system's own words are not what is told: {said}");
}

#[cfg(windows)]
#[test]
fn a_history_that_another_program_holds_is_told_as_that() {
    use std::os::windows::fs::OpenOptionsExt as _;
    let path = file("held");
    std::fs::write(&path, "").unwrap();
    // A handle that shares nothing: the file is there, and cannot be opened for reading.
    let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&path).unwrap();
    let said = history_in(&path).unwrap_err();
    assert!(said.ends_with("could not be read: another program is using it"), "{said}");
    drop(held);
    assert_eq!(history_in(&path), Ok(Vec::new()));
}
