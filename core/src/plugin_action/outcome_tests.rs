//! What a plugin's answer is read as: words, a note, nothing, or a refusal. The words that come out are the words that a person is shown, so what is left out of them is counted.

use super::outcome::{MAX_NOTE_LETTERS, MAX_TEXT, Made, Outcome, Refused, clean, read};
use serde_json::json;

fn made(answer: serde_json::Value) -> Made {
    match read(&answer) {
        Ok(Outcome::Made(made)) => made,
        other => panic!("words were expected from {answer}: {other:?}"),
    }
}

#[test]
fn a_string_is_the_words_and_a_table_may_add_one_line_of_its_own() {
    let plain = made(json!("Title: crash on start\n\nSteps:\n1. open it"));
    assert_eq!(plain.text, "Title: crash on start\n\nSteps:\n1. open it");
    assert_eq!((plain.note.as_str(), plain.hidden), ("", 0));
    let with_note = made(json!({ "text": "Привет,\nмир", "note": "made from 3 notes\nin two lines" }));
    assert_eq!(with_note.text, "Привет,\nмир");
    assert_eq!(with_note.note, "made from 3 notes in two lines", "a note is one line");
}

#[test]
fn nothing_is_an_answer_too_and_it_changes_nothing() {
    for answer in [json!(null), json!({}), json!([]), json!(""), json!("  \n\t "), json!({ "text": "" }), json!({ "text": null })] {
        assert_eq!(read(&answer), Ok(Outcome::Nothing { note: String::new() }), "{answer}");
    }
    assert_eq!(read(&json!({ "note": "nothing to turn into a task" })), Ok(Outcome::Nothing { note: "nothing to turn into a task".into() }));
}

#[test]
fn a_key_for_a_place_a_file_or_a_program_is_refused_and_not_read_as_something_else() {
    for key in ["target", "to", "path", "file", "run", "command", "send", "url", "clipboard", "texts"] {
        let answer = json!({ "text": "words", key: "anything" });
        assert_eq!(read(&answer), Err(Refused::Key(key.to_string())), "{key} is not a word of an answer");
    }
    assert_eq!(read(&json!(5)), Err(Refused::Shape));
    assert_eq!(read(&json!(true)), Err(Refused::Shape));
    assert_eq!(read(&json!(["a", "b"])), Err(Refused::Shape));
    assert_eq!(read(&json!({ "text": 5 })), Err(Refused::Kind("text")));
    assert_eq!(read(&json!({ "text": "x", "note": 5 })), Err(Refused::Kind("note")));
    assert!(!Refused::Key("run".into()).words().contains("run"), "the plugin's own key is not put in the host's words");
}

#[test]
fn what_a_person_cannot_see_is_left_out_and_counted() {
    let (cleaned, left_out) = clean("a\u{200b}b\u{202e}c\u{feff}d\u{e0041}e\u{7}f");
    assert_eq!(cleaned, "abcdef");
    assert_eq!(left_out, 5, "a zero-width space, a right-to-left override, a byte-order mark, a tag and a bell");
    let (kept, none) = clean("line one\r\nline two\rline three\tend");
    assert_eq!(kept, "line one\nline two\nline three\tend");
    assert_eq!(none, 0, "line breaks and tabs are words");
    let (family, none) = clean("a 👨\u{200d}👩\u{200d}👧 b");
    assert_eq!(family, "a 👨\u{200d}👩\u{200d}👧 b", "a joiner that joins is kept");
    assert_eq!(none, 0);
    let answer = made(json!("ok\u{202e}evil"));
    assert_eq!((answer.text.as_str(), answer.hidden), ("okevil", 1));
}

#[test]
fn an_answer_with_nothing_that_is_seen_is_the_same_as_none() {
    assert_eq!(read(&json!("\u{200b}\u{200b}")), Ok(Outcome::Nothing { note: String::new() }));
}

#[test]
fn a_long_answer_is_refused_and_not_cut() {
    let long = "x".repeat(MAX_TEXT + 1);
    assert_eq!(read(&json!(long)), Err(Refused::TooLong));
    let edge = "я".repeat(MAX_TEXT / 2);
    assert!(matches!(read(&json!(edge)), Ok(Outcome::Made(_))));
    let note = "w".repeat(MAX_NOTE_LETTERS * 3);
    assert_eq!(made(json!({ "text": "x", "note": note })).note.chars().count(), MAX_NOTE_LETTERS);
}
