//! A Thread whose pane could not be started, or ended before its program said a word: what the window keeps of the cause the server gave (`tell_not_started`), the end that it makes
//! (`Why::NotStarted`, and never a program that was not found, which is what the shell's 127 says of every pane that ended with it), and the folder that a Thread was asked to start in
//! when that folder is no folder (`asked_folder_gone`).

use super::*;
use crate::chat::{ChatLog, Event, Item};
use crate::testkit::scratch::Scratch;

/// What the server says of a pane that it could not run the shell of (`pty::spawn_shell`).
const SAID: &str = "cannot start /bin/zsh: there are too many programs running";

/// The command a Thread is started with, for a program that is in no folder of this computer.
const LINE: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- /nonexistent-cursio-test-folder/agent";

fn told(message: &str) -> ChatLog {
    let mut log = ChatLog::default();
    tell_not_started(&mut log, message);
    log
}

#[test]
fn the_cause_that_the_server_gave_is_kept_without_the_words_it_began_with() {
    assert_eq!(not_started_in(&told(SAID)), Some("/bin/zsh: there are too many programs running"));
    // Words that do not begin as the server's refusal do are kept whole.
    assert_eq!(not_started_in(&told("the limit of programs is spent")), Some("the limit of programs is spent"));
}

#[test]
fn a_pane_that_said_nothing_is_still_a_start_that_did_not_happen() {
    let log = told("");
    assert_eq!(not_started_in(&log), Some(""), "no cause, and still a pane that could not be started");
    let line = not_started_line("Claude Code", not_started_in(&log));
    assert!(line.contains("Claude Code"), "the band names the agent that did not start: {line}");
}

#[test]
fn the_band_names_the_agent_and_the_cause() {
    let line = not_started_line("Claude Code", not_started_in(&told(SAID)));
    assert!(line.contains("Claude Code") && line.contains("there are too many programs running"), "{line}");
    // A cause of white space says nothing, and an agent with no name is still told of.
    let blank = not_started_line("", Some("  "));
    assert!(!blank.trim().is_empty() && !blank.contains("  "), "{blank:?}");
}

#[test]
fn telling_it_twice_leaves_one_note() {
    let mut log = told(SAID);
    tell_not_started(&mut log, SAID);
    tell_not_started(&mut log, "cannot start /bin/zsh: another cause");
    assert_eq!(log.items.iter().filter(|item| matches!(item, Item::Note { bad: true, .. })).count(), 1);
    assert_eq!(not_started_in(&log), Some("/bin/zsh: there are too many programs running"), "the first cause stands");
}

#[test]
fn words_that_only_begin_like_the_note_are_not_the_note() {
    let mut log = ChatLog::default();
    log.apply(Event::Note { text: "the pane could not be started in time".into(), bad: true });
    log.apply(Event::Note { text: "the pane could not be started: it is quiet".into(), bad: false });
    assert_eq!(not_started_in(&log), None, "a longer sentence is no cause, and a plain note is no red one");
}

#[test]
fn the_list_leaves_the_note_out_because_the_band_says_it() {
    let log = told(SAID);
    assert!(is_ended_item(&log.items, 0), "the band says why, so the list does not say it again");
    assert!(ended_details_in(&log).is_empty(), "and nothing of it is left for the details");
}

#[test]
fn a_shell_that_never_ran_is_not_a_program_that_was_not_found() {
    // The shell's 127 is what a missing program says, and a pane that could not be started ends with it too.
    let mut never = ChatLog::default();
    assert_eq!(end_thread(&mut never, Some(127), false, Some(LINE)), Ended { code: Some(127), why: Why::NotInstalled }, "with no word of the server's, the program is what is missing");
    let mut refused = told(SAID);
    assert_eq!(end_thread(&mut refused, Some(127), false, Some(LINE)), Ended { code: Some(127), why: Why::NotStarted });
    assert!(refused.over, "and the Thread is told that it is over");
    assert_eq!(ended_from_log(&told(SAID), Some(LINE)), Ended { code: None, why: Why::NotStarted }, "a Thread that is read back from its log says the same");
}

#[test]
fn a_start_that_did_not_happen_is_a_start_the_person_may_try_again() {
    assert!(Why::NotStarted.is_a_start());
}

#[test]
fn the_folder_that_a_thread_was_asked_to_start_in_is_gone_when_its_program_never_spoke() {
    let scratch = Scratch::new("asked-gone");
    let gone = scratch.path().join("app");
    assert_eq!(asked_folder_gone(Some(&gone), false), Some(gone.clone()));
    assert_eq!(asked_folder_gone(Some(&gone), true), None, "a program that spoke said its own folder, which is the other way of telling");
}

#[test]
fn a_folder_that_is_there_or_that_nobody_asked_for_is_not_gone() {
    let scratch = Scratch::new("asked-there");
    let there = scratch.create().to_path_buf();
    assert_eq!(asked_folder_gone(Some(&there), false), None);
    assert_eq!(asked_folder_gone(None, false), None);
}
