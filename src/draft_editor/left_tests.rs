//! The record of a hand-off to the person's editor and what the next window makes of it (`left.rs`): the words that the editor left in a file are the Thread's draft when the window that handed it over
//! is gone, and nothing is taken away before the draft that holds them is written.

use super::FILE_START;
use super::left::{Handoff, adopt, folder, forget, keep};
use std::path::Path;
use crate::testkit::scrollsave::use_test_draft_dir;

/// The number of a process that has ended and is not running now.
fn dead_window() -> u32 {
    let mut child = std::process::Command::new("true").spawn().expect("a program that ends at once");
    let number = child.id();
    child.wait().expect("it ended");
    number
}

fn keys() -> Vec<String> {
    vec!["chat-session::s1".to_string(), "chat-pane::3".to_string()]
}

/// A hand-off of `window` for the Thread of `keys()`, with the file in `folder` as the editor left it.
fn handed_off(state: &Path, folder: &Path, window: u32, was: &str, left: &str) -> Handoff {
    let file = folder.join(format!("{FILE_START}{window}-0.md"));
    std::fs::write(&file, format!("{left}\n")).unwrap();
    let handoff = Handoff { file, was: was.to_string(), keys: keys(), window };
    keep(state, &handoff).unwrap();
    handoff
}

fn saved(state: &Path, text: &str) {
    let draft = crate::scrollsave::ChatDraft { text: text.to_string(), ..Default::default() };
    crate::scrollsave::write_chat_draft_in(state, &keys(), &draft).unwrap();
}

fn saved_text(state: &Path) -> String {
    crate::scrollsave::read_chat_draft_in(state, &keys()).map(|draft| draft.text).unwrap_or_default()
}

fn records(state: &Path) -> usize {
    std::fs::read_dir(folder(state)).map(|entries| entries.flatten().count()).unwrap_or(0)
}

#[test]
fn what_the_editor_left_is_the_draft_when_the_window_that_handed_it_over_is_gone() {
    let drafts = use_test_draft_dir("editor-left-edited");
    let folder = crate::testkit::scratch::fresh("editor-left-edited");
    let state = drafts.path();
    saved(state, "first words");
    let handoff = handed_off(state, &folder, dead_window(), "first words", "first words\nand what the editor added");
    assert!(adopt(state, &keys()), "the saved draft changed");
    assert_eq!(saved_text(state), "first words\nand what the editor added");
    assert!(!handoff.file.exists(), "the file in the project goes");
    assert_eq!(records(state), 0, "and so does the record");
    assert!(!adopt(state, &keys()), "a second look finds nothing to do");
}

#[test]
fn words_that_were_put_in_the_field_since_stay_in_front_of_what_the_editor_left() {
    let drafts = use_test_draft_dir("editor-left-since");
    let folder = crate::testkit::scratch::fresh("editor-left-since");
    let state = drafts.path();
    saved(state, "first words, and these after the editor was asked");
    handed_off(state, &folder, dead_window(), "first words", "first words, edited");
    assert!(adopt(state, &keys()));
    assert_eq!(saved_text(state), "first words, and these after the editor was asked\n\nfirst words, edited", "no words are lost");
}

#[test]
fn a_file_that_the_editor_did_not_change_is_only_taken_away() {
    let drafts = use_test_draft_dir("editor-left-same");
    let folder = crate::testkit::scratch::fresh("editor-left-same");
    let state = drafts.path();
    saved(state, "first words");
    let handoff = handed_off(state, &folder, dead_window(), "first words", "first words");
    assert!(!adopt(state, &keys()), "the draft is as it was");
    assert_eq!(saved_text(state), "first words");
    assert!(!handoff.file.exists() && records(state) == 0, "the stray file and its record are gone");
}

#[test]
fn a_hand_off_of_a_window_that_is_running_is_that_windows_own_and_so_is_one_of_another_thread() {
    let drafts = use_test_draft_dir("editor-left-alive");
    let folder = crate::testkit::scratch::fresh("editor-left-alive");
    let state = drafts.path();
    saved(state, "first words");
    // This process is running: it is the window that made the file.
    let own = handed_off(state, &folder, std::process::id(), "first words", "first words, edited");
    assert!(!adopt(state, &keys()), "the editor of a running window is not taken from it");
    assert!(own.file.exists() && records(state) == 1);
    // A window that is gone, for another Thread.
    let other = handed_off(state, &folder, dead_window(), "other", "other, edited");
    let mut theirs = other.clone();
    theirs.keys = vec!["chat-session::another".to_string()];
    keep(state, &theirs).unwrap();
    assert!(!adopt(state, &keys()), "the words of another Thread are not this one's");
    assert!(other.file.exists());
    // A window that is gone, whose Thread had a pane with the number that this Thread has now: the number is no name, a restarted server hands it out again.
    let numbered = handed_off(state, &folder, dead_window(), "numbered", "numbered, edited");
    let mut by_number = numbered.clone();
    by_number.keys = vec!["chat-pane::3".to_string()];
    keep(state, &by_number).unwrap();
    assert!(!adopt(state, &keys()), "a pane's number says nothing of whose words these are");
    assert!(numbered.file.exists());
    assert_eq!(saved_text(state), "first words");
}

#[test]
fn a_hand_off_that_ended_leaves_no_record_and_a_file_that_is_not_text_is_not_taken_away() {
    let drafts = use_test_draft_dir("editor-left-forget");
    let folder = crate::testkit::scratch::fresh("editor-left-forget");
    let state = drafts.path();
    let ended = handed_off(state, &folder, dead_window(), "was", "edited");
    assert_eq!(records(state), 1);
    forget(state, &ended.file);
    assert_eq!(records(state), 0, "the record goes with the hand-off");
    assert!(!adopt(state, &keys()), "nothing is left to take");
    // The editor left bytes that are no text: the file is the person's to look at, the record is not kept for it.
    let binary = handed_off(state, &folder, dead_window(), "was", "edited");
    std::fs::write(&binary.file, [0xff, 0xfe, 0x00, 0x9f]).unwrap();
    assert!(!adopt(state, &keys()));
    assert!(binary.file.exists(), "the file stays");
    assert_eq!(records(state), 0, "and is not looked at again");
}
