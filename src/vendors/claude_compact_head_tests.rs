//! A Claude Code session whose file opens with the summary of a compaction (`isCompactSummary`) is called by what the person asked, not by the summary.
//! The summary is a line of the role `user` that nobody of the session typed; the head of a file that gives a row its first words skips a helper's lines
//! and a program's notes, and skips this by its flag as well, whatever its words are. The lines have the keys that Claude Code writes (read from a real
//! compacted session, names and types only: the summary's `content` is one string and the line also says `isVisibleInTranscriptOnly`). Stand-in files in
//! a scratch folder only.

use super::claude::claude_head;
use serde_json::json;
use std::path::PathBuf;

const BEGINS: &str = "This session is being continued from a previous conversation";

/// A message that the person typed.
fn typed(text: &str) -> String {
    json!({ "type": "user", "cwd": crate::testkit::whole("/work/app"), "message": { "role": "user", "content": text } }).to_string()
}

/// The summary that stands where the session was compacted, with its flag, as Claude Code writes it: the text is the one string of `content`.
fn summary(text: &str) -> String {
    json!({ "type": "user", "isVisibleInTranscriptOnly": true, "isCompactSummary": true, "cwd": crate::testkit::whole("/work/app"), "message": { "role": "user", "content": text } }).to_string()
}

/// The same summary with its text in a block, the other way that a line of the role `user` holds words.
fn summary_in_a_block(text: &str) -> String {
    json!({ "type": "user", "isCompactSummary": true, "cwd": crate::testkit::whole("/work/app"), "message": { "role": "user", "content": [{ "type": "text", "text": text }] } }).to_string()
}

/// A session file with these lines.
fn file_of(name: &str, lines: &[String]) -> PathBuf {
    let file = crate::testkit::scratch::fresh(name).join("5f2c0a10-1111-4222-8333-444455556666.jsonl");
    std::fs::write(&file, lines.join("\n") + "\n").unwrap();
    file
}

/// The first words that a row of the session says, and whether they are a name.
fn shown(lines: &[String]) -> Option<(String, bool)> {
    claude_head(&file_of("claude-compact-head", lines)).expect("a head").shown()
}

#[test]
fn a_session_that_opens_with_its_summary_is_called_by_what_the_person_asked_next() {
    let words = format!("{BEGINS} that ran out of context. The summary below covers the earlier portion.");
    let head = claude_head(&file_of("claude-compact-head-first", &[summary(&words), typed("fix the footer that overflows")])).expect("a head");
    assert_eq!(head.title.as_deref(), Some("fix the footer that overflows"));
    assert_eq!(head.shown(), Some(("fix the footer that overflows".to_string(), false)));
}

#[test]
fn the_flag_is_enough_for_a_summary_in_other_words() {
    let rows = [summary("Earlier: the footer overflowed and the build was red."), typed("now the tests")];
    assert_eq!(shown(&rows), Some(("now the tests".to_string(), false)));
}

#[test]
fn a_summary_whose_text_is_in_a_block_is_left_out_as_well() {
    let rows = [summary_in_a_block("Earlier: the footer overflowed."), typed("now the tests")];
    assert_eq!(shown(&rows), Some(("now the tests".to_string(), false)));
}

#[test]
fn a_file_that_holds_only_the_summary_is_no_row() {
    assert_eq!(shown(&[summary("Earlier: the footer overflowed.")]), None, "nothing was asked in it");
}

#[test]
fn a_helper_and_a_note_of_a_program_are_still_left_out_and_so_is_a_person_who_quotes_the_summary() {
    let helper = json!({ "type": "user", "isSidechain": true, "message": { "role": "user", "content": "a helper's task" } }).to_string();
    let note = json!({ "type": "user", "isMeta": true, "message": { "role": "user", "content": "added by the program" } }).to_string();
    assert_eq!(shown(&[helper, note, typed("fix the footer")]), Some(("fix the footer".to_string(), false)));
    // The words in the middle of what a person typed are theirs.
    let question = format!("what does \"{BEGINS}\" mean?");
    assert_eq!(shown(&[summary("Earlier: the build was red."), typed(&question)]), Some((question.clone(), false)));
}
