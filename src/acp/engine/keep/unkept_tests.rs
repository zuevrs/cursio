//! The turn whose files could not be kept for the disk's sake says so under its answer, in one calm line, when the agent changed files in it: the card that undoes the turn is not
//! there, and nothing else said why. Where nothing was changed there is no way back to miss, and a reason that is a fact of the folder (no git, too big) is the footer's.

use super::*;
use crate::acp::tests::{Talk, chatty};

/// What git says when the disk is full: its own line, with the call that failed in front of it.
const DISK_FULL: &str = "add: error: unable to write file src/main.rs: No space left on device";

fn git_said(said: &str) -> checkpoint::Error {
    checkpoint::Error::Git(said.to_string())
}

/// What the engine tells a window when a turn that began with a snapshot that failed with `error` is over, and the agent did (or did not) change files in it.
fn told_at_the_end(error: &checkpoint::Error, changed_files: bool) -> Vec<chat::Event> {
    let mut talk = Talk::new(chatty());
    talk.up();
    let mut out = Vec::new();
    talk.engine.keep_failed(error, false, &mut out);
    if changed_files {
        let began = chat::Event::ToolBegan { id: "t1".into(), title: "Edit src/main.rs".into(), kind: "edit".into(), parent: None, agent: None, args: None };
        assert!(talk.engine.keep_holds_back(began).is_some(), "nothing holds a call back where no end is being kept");
    }
    out.clear();
    talk.engine.keep_end(&mut out);
    out.into_iter().filter_map(|told| if let Out::Chat(event) = told { Some(event) } else { None }).collect()
}

fn the_line(told: &[chat::Event]) -> Vec<&str> {
    told.iter().filter_map(|event| if let chat::Event::Note { text, bad: false } = event { Some(text.as_str()) } else { None }).collect()
}

#[test]
fn the_words_for_the_disk_are_the_ones_that_say_it_everywhere_and_any_other_reason_has_none() {
    for (said, words) in [
        (DISK_FULL, "the disk is full"),
        ("fatal: unable to create temporary file: No space left on device", "the disk is full"),
        ("write-tree: error: Disk quota exceeded", "the disk is full"),
        ("shadow store: the disk is full", "the disk is full"),
        ("update-ref: error: cannot lock ref: Read-only file system", "the disk is read-only"),
        ("add: fatal: Unable to create '/work/.git/index.lock': Permission denied", "permission was denied"),
    ] {
        assert_eq!(disk_why(&git_said(said)).as_deref(), Some(words), "{said}");
    }
    for error in [
        git_said("fatal: unable to read tree"),
        git_said("git did not answer in 60s"),
        checkpoint::Error::NoGit,
        checkpoint::Error::NotARepo("/work/gone is not a folder".into()),
        checkpoint::Error::TooBig { what: "more than 50000 files".into(), files: 60_000, bytes: 0 },
        checkpoint::Error::Missing("No space left on device".into()),
    ] {
        assert_eq!(disk_why(&error), None, "{error:?}: a fact of the folder or of git, not of the disk");
    }
}

#[test]
fn a_turn_that_changed_files_while_the_disk_was_full_says_that_undo_is_off_for_it_in_one_calm_line() {
    let told = told_at_the_end(&git_said(DISK_FULL), true);
    assert_eq!(the_line(&told), ["Undo is off for this turn because the files could not be kept: the disk is full"], "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Note { bad: true, .. })), "no red row: nothing failed that the person has to mend");
}

#[test]
fn a_turn_that_changed_no_file_says_nothing_of_undo_for_there_is_nothing_to_undo() {
    let told = told_at_the_end(&git_said(DISK_FULL), false);
    assert!(the_line(&told).is_empty(), "{told:?}");
}

#[test]
fn a_reason_that_is_a_fact_of_the_folder_is_the_footer_s_and_is_not_said_under_the_turn() {
    for error in [checkpoint::Error::TooBig { what: "more than 50000 files".into(), files: 60_000, bytes: 0 }, checkpoint::Error::NoGit, git_said("fatal: unable to read tree")] {
        let told = told_at_the_end(&error, true);
        assert!(the_line(&told).is_empty(), "{error:?}: {told:?}");
    }
}

#[test]
fn the_line_is_of_one_turn_and_the_next_turn_that_keeps_its_files_has_none() {
    let mut talk = Talk::new(chatty());
    talk.up();
    let mut out = Vec::new();
    talk.engine.keeping.unkept = disk_why(&git_said(DISK_FULL));
    talk.engine.keeping.edited = true;
    talk.engine.keep_end(&mut out);
    assert_eq!(out.iter().filter(|told| matches!(told, Out::Chat(chat::Event::Note { .. }))).count(), 1, "said once, at the end of its turn");
    out.clear();
    talk.engine.keep_end(&mut out);
    assert!(!out.iter().any(|told| matches!(told, Out::Chat(chat::Event::Note { .. }))), "and not again at the end of a turn that has nothing of it");
}
