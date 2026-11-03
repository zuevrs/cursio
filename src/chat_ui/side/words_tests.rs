//! The words of a failed side: each failure that is known is one plain sentence with the agent's own text kept behind `Details`, and a failure that
//! is not known is said as it was (`words.rs`, `fix174` t5). One row of `ROWS` is one known way to fail, with the text the agent's program really
//! wrote for it.

use super::words::{in_a_toast, said};

const ID: &str = "01a19dcf-67d4-73f2-8379-f6fc06616d7e";

/// The sentence for a copy that could not be made, and for a session that is not found, and for an agent that has no way to only read.
const COPY: &str = "omp could not copy this Thread. Try again after its next message.";
const FIND: &str = "omp could not find the session of this Thread. Try again after its next message.";
const OPEN: &str = "omp could not open a session for this side. Try again after its next message.";
const NO_WAY: &str = "omp cannot be asked on the side: it has no way to only read.";

/// (what the agent's program or the engine wrote, the sentence that a person is told for it)
fn rows() -> Vec<(String, &'static str)> {
    vec![
        // The picture of 2026-11-02 (10): the Thread's session id was sent as the id of a message to fork at.
        (format!("no session: Invalid entry ID for forking: {ID}"), COPY),
        (format!("Invalid entry ID for forking: {ID}"), COPY),
        // The copy that now stands in its place can fail at the two steps it has.
        (format!("no session: omp could not copy the session {ID}: no file of it was found under /Users/x/.omp/agent/sessions"), COPY),
        (format!("omp could not copy the session {ID}: permission denied"), COPY),
        (format!("no session: omp could not go to the copy of the session {ID}: omp cancelled the switch to that session"), COPY),
        // The agent no longer has the session.
        (format!("no session: Internal error (ACP session not found: {ID})"), FIND),
        ("Session not found".to_string(), FIND),
        (format!("no session: no such session: {ID}"), FIND),
        // The agent has no mode in which it only reads (the engine's fatal, `hold_for_side`).
        ("omp says no such setting, and not `plan` for its `mode`: it cannot be asked on the side, which only reads".to_string(), NO_WAY),
        ("omp offers default, and not `plan` for its `mode`: it cannot be asked on the side, which only reads".to_string(), NO_WAY),
        // A failure of the same kind that no row knows is still a plain sentence about the session, and the agent's text is behind `Details`.
        ("no session: something nobody has seen yet".to_string(), OPEN),
    ]
}

#[test]
fn every_known_failure_of_a_side_is_one_plain_sentence_and_keeps_the_agents_own_text_behind_details() {
    for (raw, sentence) in rows() {
        let got = said("omp", &raw);
        assert_eq!(got.line, sentence, "{raw}");
        assert_eq!(got.details, raw, "the agent's words are kept as it said them: {raw}");
        assert!(!got.line.contains(ID) && !got.line.to_lowercase().contains("entry id"), "no id and no word of the protocol in a sentence: {}", got.line);
    }
}

#[test]
fn a_failure_that_no_row_knows_is_said_as_it_was_with_nothing_behind_details() {
    for (raw, line) in [
        ("it ended before it could be asked", "It ended before it could be asked."),
        ("it did not open within a minute", "It did not open within a minute."),
        ("the program could not be run: no such file", "The program could not be run: no such file."),
        ("Something went wrong.", "Something went wrong."),
    ] {
        let got = said("omp", raw);
        assert_eq!((got.line.as_str(), got.details.as_str()), (line, ""), "{raw}");
    }
}

#[test]
fn the_agent_is_named_as_the_thread_names_it_and_an_agent_that_has_no_name_is_the_agent() {
    assert_eq!(said("Codex", &format!("no session: Invalid entry ID for forking: {ID}")).line, "Codex could not copy this Thread. Try again after its next message.");
    assert_eq!(said("", "Session not found").line, "The agent could not find the session of this Thread. Try again after its next message.");
    assert_eq!(said("  ", "Session not found").line, "The agent could not find the session of this Thread. Try again after its next message.");
}

#[test]
fn the_same_failures_are_said_the_same_way_in_a_line_of_the_window_and_every_other_reason_is_left_as_it_was() {
    for (raw, sentence) in rows() {
        let sentence = sentence.to_string();
        assert_eq!(in_a_toast("omp", &raw), sentence, "{raw}");
    }
    // The reasons that a Thread gives for having no side to offer are plain already (`Why::words`), and are not touched.
    for plain in ["nothing has been said in this Thread yet", "the Thread is still opening", "omp did not say it can fork a session"] {
        assert_eq!(in_a_toast("omp", plain), plain);
    }
}

#[test]
fn what_is_said_of_a_failure_is_the_same_whatever_the_case_of_the_programs_words() {
    assert_eq!(said("omp", "NO SESSION: INVALID ENTRY ID FOR FORKING").line, COPY);
    assert_eq!(said("omp", "session NOT FOUND").line, FIND);
}
