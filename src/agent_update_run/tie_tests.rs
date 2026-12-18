//! What an update that took is for the program that the next Thread runs (`tie`), with the disk given as plain functions: no file is looked at, no program is started and no environment is read, and
//! every place and every version below is made up.

use super::tie::{named_program, tie, Next, Tie};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

fn place(name: &str) -> PathBuf {
    std::env::temp_dir().join("made-up-places").join(name).join("claude")
}

/// Two places are one file where they are the same text: nothing is looked at.
fn same(one: &Path, other: &Path) -> bool {
    one == other
}

/// A version is newer where it sorts higher as text of equal length: enough for the made-up `2.1.2` and `2.1.9`.
fn newer(installed: &str, newest: &str) -> bool {
    installed < newest
}

fn never_read(_: &Path) -> Result<String, String> {
    panic!("the program that a Thread runs is read only where it is another file than the one that changed");
}

fn says(version: &'static str) -> impl FnOnce(&Path) -> Result<String, String> {
    move |_| Ok(version.to_string())
}

#[test]
fn a_thread_that_runs_the_copy_that_changed_is_told_as_it_took_and_nothing_is_read() {
    let updated = place("one");
    assert_eq!(tie("2.1.9", &updated, &Next::Found(updated.clone()), same, newer, never_read), Tie::Took);
    assert_eq!(tie("2.1.9", &updated, &Next::Named(updated.clone()), same, newer, never_read), Tie::Took, "the person named the copy that changed");
}

#[test]
fn where_nothing_is_known_of_what_a_thread_runs_the_update_took_and_nothing_is_read() {
    assert_eq!(tie("2.1.9", &place("one"), &Next::Unknown, same, newer, never_read), Tie::Took);
}

#[test]
fn another_file_that_says_the_version_that_the_row_says_is_told_as_it_took() {
    let (updated, other) = (place("one"), place("other"));
    assert_eq!(tie("2.1.9", &updated, &Next::Found(other.clone()), same, newer, says("2.1.9")), Tie::Took);
    assert_eq!(tie("2.1.9", &updated, &Next::Named(other), same, newer, says("2.1.9")), Tie::Took, "a program of the person's own that says the new version is the new version");
}

#[test]
fn an_older_copy_that_a_thread_runs_is_where_the_agent_stayed_and_the_changed_copy_is_named() {
    let (updated, run) = (place("one"), place("other"));
    assert_eq!(
        tie("2.1.9", &updated, &Next::Found(run.clone()), same, newer, says("2.1.2")),
        Tie::Stayed { still: "2.1.2".into(), elsewhere: Some((run, updated)) },
        "the copy that runs first, then the copy that the line changed"
    );
}

#[test]
fn a_program_that_the_person_named_is_where_the_agent_stayed_and_is_never_named_back() {
    let (updated, named) = (place("one"), place("named-by-the-person"));
    let came = tie("2.1.9", &updated, &Next::Named(named.clone()), same, newer, says("2.1.2"));
    assert_eq!(came, Tie::Stayed { still: "2.1.2".into(), elsewhere: None });
    let told = format!("{came:?} {:?}", Next::Named(named));
    assert!(!told.contains("named-by-the-person"), "no place of the person's own is in what is told or logged: {told}");
}

#[test]
fn a_program_that_says_a_higher_version_than_the_one_that_changed_is_not_named_as_another_copy() {
    let (updated, run) = (place("one"), place("other"));
    assert_eq!(
        tie("2.1.9", &updated, &Next::Found(run), same, newer, says("3.0.0")),
        Tie::Stayed { still: "3.0.0".into(), elsewhere: None },
        "the copy that runs is not older, so the row has no other copy to send the person to"
    );
}

#[test]
fn a_program_that_does_not_say_its_version_is_told_as_one_that_could_not_be_read_and_why() {
    let (updated, run) = (place("one"), place("other"));
    let silent = |_: &Path| Err("it did not answer".to_string());
    assert_eq!(tie("2.1.9", &updated, &Next::Found(run.clone()), same, newer, silent), Tie::Unread { why: "it did not answer".into() });
    assert_eq!(tie("2.1.9", &updated, &Next::Named(run), same, newer, silent), Tie::Unread { why: "it did not answer".into() });
}

#[test]
fn a_word_names_a_program_only_as_a_whole_place() {
    let whole = place("named");
    assert_eq!(named_program(whole.as_os_str()), Some(whole));
    assert_eq!(named_program(OsStr::new("")), None, "an empty word names none: the adapter takes it for none");
    assert_eq!(named_program(OsStr::new("claude")), None, "a bare name is found by the adapter's own rules");
    assert_eq!(named_program(OsStr::new("bin/claude")), None, "a place that is relative to the folder of a Thread is the adapter's to find");
}
