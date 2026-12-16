//! What is written for a draft and for a queue is never more than what the reader of the same file takes (b4583). A file that the reader skips is the person's unsent words, lost at the
//! next start with nothing said; so the writer fits what it writes to the one limit of its pair, and when something has to go it is the oldest. Each test has a folder of its own.

use super::*;
use crate::testkit::scratch;

fn keys_of(name: &str) -> Vec<String> {
    vec![format!("chat-session::{name}")]
}

fn line(text: String) -> QueuedLine {
    QueuedLine { text, files: Vec::new(), ..QueuedLine::default() }
}

fn edit(ix: usize, text: String) -> SavedEdit {
    SavedEdit { ix, text, files: Vec::new() }
}

#[test]
fn a_queue_that_is_more_than_its_file_holds_is_written_as_far_as_its_oldest_lines_go() {
    let state = scratch::fresh("queue-fit");
    let keys = vec!["queue-session:three-long-lines".to_string()];
    let items: Vec<QueuedLine> = ["a", "b", "c"].iter().map(|letter| line(letter.repeat(120 * 1024))).collect();
    write_queue_in(&state, &keys, &items).unwrap();
    assert_eq!(read_queue_in(&state, &keys), items[..2], "the two oldest lines go in the file, and the newest is the one that is left out");
}

#[test]
fn a_queue_whose_oldest_line_alone_is_too_long_leaves_no_older_file_to_bring_back_a_line_that_was_sent() {
    let state = scratch::fresh("queue-stale");
    let keys = vec!["queue-session:one-long-line".to_string()];
    let sent = vec![line("a line that goes to the agent now".into())];
    write_queue_in(&state, &keys, &sent).unwrap();
    assert_eq!(read_queue_in(&state, &keys), sent);
    // It was sent; the one line that is queued now is more than any file holds, and the file of the line that went must not stay as it was.
    write_queue_in(&state, &keys, &[line("x".repeat(300 * 1024))]).unwrap();
    assert!(read_queue_in(&state, &keys).is_empty(), "the line that was sent came back from the older file");
}

// Mended to the new fact: the cap of a text is a megabyte now (`DRAFT_MAX_BYTES`, as many as the field takes as words), so the edit that is cut is one that is over it, as three hundred KiB was over 64.
#[test]
fn an_edit_longer_than_the_cap_of_a_text_is_written_cut_to_it_and_the_draft_is_read_back() {
    let state = scratch::fresh("draft-edit");
    let keys = keys_of("one-long-edit");
    let draft = ChatDraft { text: "the next message".into(), edits: vec![edit(3, "e".repeat(DRAFT_MAX_BYTES + 300 * 1024))], open_edit: Some(3), ..Default::default() };
    write_chat_draft_in(&state, &keys, &draft).unwrap();
    let back = read_chat_draft_in(&state, &keys).expect("a draft that was written is read: the file is not one that the reader skips");
    assert_eq!(back.text, "the next message");
    assert_eq!((back.edits.len(), back.open_edit), (1, Some(3)), "the edit and its being open are kept");
    assert_eq!(back.edits[0].text, "e".repeat(DRAFT_MAX_BYTES), "the edit is cut to what a text is cut to");
}

#[test]
fn a_text_of_control_characters_that_json_spells_in_six_bytes_each_is_read_back_whole() {
    let state = scratch::fresh("draft-escapes");
    let keys = keys_of("escapes");
    // A paste of coloured terminal output is made of them; with a file attached the draft is written as JSON, where each is `\u001b`.
    let draft = ChatDraft { text: "\x1b".repeat(DRAFT_MAX_BYTES), files: vec!["/tmp/shot.png".into()], ..Default::default() };
    write_chat_draft_in(&state, &keys, &draft).unwrap();
    assert_eq!(read_chat_draft_in(&state, &keys), Some(draft));
}

#[test]
fn edits_that_are_more_than_the_file_holds_give_up_the_oldest_first_and_an_edit_that_was_open_is_closed_with_it() {
    let state = scratch::fresh("draft-edits-many");
    let keys = keys_of("eight-edits");
    // Mended to the new fact: a text is cut to a megabyte now, so it takes eight edits of a megabyte each to be more than any file of a draft holds (six megabytes and a little); each is a letter
    // of its own so that they can be told apart.
    let edits: Vec<SavedEdit> = (1..=8).map(|ix| edit(ix, char::from(b'a' + ix as u8).to_string().repeat(DRAFT_MAX_BYTES))).collect();
    let draft = ChatDraft { text: "words in the composer".into(), edits: edits.clone(), open_edit: Some(1), ..Default::default() };
    write_chat_draft_in(&state, &keys, &draft).unwrap();
    let back = read_chat_draft_in(&state, &keys).expect("the draft is read back: the file is no more than the reader takes");
    assert_eq!(back.text, "words in the composer", "what is typed in the composer is kept before any edit is given up");
    let kept: Vec<usize> = back.edits.iter().map(|edit| edit.ix).collect();
    assert!(!kept.is_empty() && kept.last() == Some(&8), "the newest edit is kept: {kept:?}");
    assert_eq!(back.edits, edits[edits.len() - kept.len()..], "what is given up is the oldest, one after another, and what stays is whole: {kept:?}");
    assert_eq!(back.open_edit, None, "the edit that was open was the oldest, and it is not kept, so it is no longer open");
    assert!(kept.len() < edits.len(), "some had to go");
}
