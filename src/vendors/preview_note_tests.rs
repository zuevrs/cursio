//! What the preview of a session says of the note that Cursio puts before the person's first words (`acp::first_turn_note_with`: the briefing of the Thread and the standing instructions, and a last line that ends them).
//!
//! An agent that is not told in its system prompt keeps the note in its own record WITH the first message, as one text, and the replay of the session leaves the note out and shows the words after it
//! (`acp::transcript`, `acp::after_the_note`). So must the preview, which the replay takes the place of: a Thread that goes back to a session must not show, for a moment, the app's own note as the first message of the
//! person's. The records are made by the tests in the shapes that each program was SEEN to write; every word in them is made up.

use crate::chat::PreviewRow;
use crate::sessions::tail::{EXCHANGES, last_of};
use crate::vendors::session_picks_fixture::place;
use serde_json::json;

const ID: &str = "11111111-2222-4333-8444-555555555555";
const WORDS: &str = "Please add a retry to the fetch helper";
const DONE: &str = "Done, with a back-off.";

/// The note as the first turn of a Thread puts it, with standing instructions, and the words of the person after it as one text.
fn with_the_note(words: &str) -> String {
    format!("{}\n\n{words}", crate::acp::first_turn_note_with(Some("You run in Cursio. You can read the panes beside you."), "Answer in French."))
}

/// The note alone, as an agent that is given it as a message of its own keeps it.
fn the_note() -> String {
    crate::acp::first_turn_note_with(Some("You run in Cursio. You can read the panes beside you."), "Answer in French.")
}

fn wanted() -> Vec<PreviewRow> {
    vec![PreviewRow { user: true, text: WORDS.to_string(), at: None }, PreviewRow { user: false, text: DONE.to_string(), at: None }]
}

fn without_times(rows: Vec<PreviewRow>) -> Vec<PreviewRow> {
    rows.into_iter().map(|row| PreviewRow { at: None, ..row }).collect()
}

fn lines(lines: &[String]) -> String {
    lines.iter().map(|line| format!("{line}\n")).collect()
}

#[test]
fn the_note_is_cut_from_the_first_message_of_the_rows_and_a_message_that_is_only_the_note_is_no_message() {
    let note = the_note();
    assert!(crate::acp::begins_with_the_note(&note) && crate::acp::begins_with_the_note(&with_the_note(WORDS)), "the note of this test is the note of the app");
    let quote = format!("A later message that quotes it: {note}");
    let rows = vec![
        PreviewRow { user: true, text: with_the_note(WORDS), at: Some(5) },
        PreviewRow { user: false, text: DONE.to_string(), at: Some(6) },
        PreviewRow { user: true, text: note.clone(), at: Some(7) },
        PreviewRow { user: false, text: "An answer to the note alone".to_string(), at: Some(8) },
        PreviewRow { user: true, text: quote.clone(), at: Some(9) },
        PreviewRow { user: false, text: "A last answer".to_string(), at: Some(10) },
    ];
    let shown: Vec<(bool, String, Option<u64>)> = last_of(rows, EXCHANGES).into_iter().map(|row| (row.user, row.text, row.at)).collect();
    assert_eq!(
        shown,
        [
            (true, WORDS.to_string(), Some(5)),
            (false, DONE.to_string(), Some(6)),
            // The message that was only the note is gone; its answer stays.
            (false, "An answer to the note alone".to_string(), Some(8)),
            // A message that only quotes the note somewhere in its text is the person's.
            (true, quote, Some(9)),
            (false, "A last answer".to_string(), Some(10)),
        ]
    );
}

#[test]
fn a_session_whose_only_message_of_the_person_is_the_note_has_no_preview() {
    let rows = vec![
        PreviewRow { user: true, text: the_note(), at: None },
        PreviewRow { user: false, text: "An answer".to_string(), at: None },
    ];
    assert!(last_of(rows, EXCHANGES).is_empty());
}

#[test]
fn the_preview_of_grok_leaves_out_the_note_whether_it_is_one_block_or_two() {
    let home = place("note-grok").join(".grok");
    let dir = home.join("sessions/%2Fwork").join(ID);
    std::fs::create_dir_all(&dir).unwrap();
    let one = json!({"type": "user", "prompt_index": 0, "content": [{"type": "text", "text": format!("<user_query>\n{}\n</user_query>", with_the_note(WORDS))}]}).to_string();
    let two = json!({"type": "user", "prompt_index": 0, "content": [
        {"type": "text", "text": format!("<user_query>\n{}\n</user_query>", the_note())},
        {"type": "text", "text": format!("<user_query>\n{WORDS}\n</user_query>")},
    ]})
    .to_string();
    let answer = json!({"type": "assistant", "content": DONE}).to_string();
    for first in [one, two] {
        std::fs::write(dir.join("chat_history.jsonl"), lines(&[first, answer.clone()])).unwrap();
        assert_eq!(without_times(super::grok_tail::rows_in(&home, ID, 8)), wanted());
    }
}

#[test]
fn the_preview_of_droid_leaves_out_the_note_whether_it_is_one_block_or_two() {
    let home = place("note-droid").join(".factory");
    let dir = home.join("sessions/-work");
    std::fs::create_dir_all(&dir).unwrap();
    let user = |blocks: Vec<String>| {
        let content: Vec<_> = blocks.iter().map(|text| json!({"type": "text", "text": text})).collect();
        json!({"type": "message", "timestamp": "2026-12-11T10:00:05.000Z", "message": {"role": "user", "content": content}}).to_string()
    };
    let answer = json!({"type": "message", "timestamp": "2026-12-11T10:00:20.000Z", "message": {"role": "assistant", "content": [{"type": "text", "text": DONE}]}}).to_string();
    for first in [user(vec![with_the_note(WORDS)]), user(vec![the_note(), WORDS.to_string()])] {
        std::fs::write(dir.join(format!("{ID}.jsonl")), lines(&[first, answer.clone()])).unwrap();
        assert_eq!(without_times(super::droid_tail::rows_in(&home, ID, 8)), wanted());
    }
}

#[test]
fn the_preview_of_antigravity_leaves_out_the_note_inside_the_request() {
    let home = place("note-agy").join(".gemini/antigravity-cli");
    let dir = home.join("brain").join(ID).join(".system_generated/logs");
    std::fs::create_dir_all(&dir).unwrap();
    let content = format!("<USER_REQUEST>\n{}\n</USER_REQUEST>\n<ADDITIONAL_METADATA>\nThe made-up time is ten past ten.\n</ADDITIONAL_METADATA>", with_the_note(WORDS));
    let first = json!({"type": "USER_INPUT", "source": "USER_EXPLICIT", "status": "DONE", "created_at": "2026-12-11T10:00:05Z", "content": content}).to_string();
    let answer = json!({"type": "PLANNER_RESPONSE", "source": "MODEL", "status": "DONE", "created_at": "2026-12-11T10:00:20Z", "content": DONE}).to_string();
    std::fs::write(dir.join("transcript_full.jsonl"), lines(&[first, answer])).unwrap();
    assert_eq!(without_times(super::antigravity_tail::rows_in(&home, ID, 8)), wanted());
}

#[test]
fn the_preview_of_hermes_agent_and_of_devin_leaves_out_the_note_in_the_first_message() {
    // What `sqlite3 -json` answers for each of them, the newest first: the row of the person with the note and the words as one text, and the answer under it.
    let answer = json!([{"role": "assistant", "text": DONE, "at": 1_796_000_010u64}, {"role": "user", "text": with_the_note(WORDS), "at": 1_796_000_000u64}]).to_string();
    assert_eq!(without_times(super::hermes_tail::rows_of(answer.as_bytes(), 8)), wanted(), "Hermes Agent");
    assert_eq!(without_times(super::devin_tail::rows_of(answer.as_bytes(), 8)), wanted(), "Devin");
}
