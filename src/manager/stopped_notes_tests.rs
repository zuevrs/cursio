//! What the Thread of a Manager says of a helper that was stopped: it was stopped, it did not finish, and the words that it ended with are no answer to quote. A helper that finished is
//! quoted as it always was, and so is one that failed. The three places that word a helper's report (the note, the sentence after the name, the row of the report) say it one way.

use super::*;

const QUOTES: [char; 2] = ['\u{201c}', '\u{201d}'];

#[test]
fn a_helper_that_ended_with_the_words_of_a_stop_is_told_as_stopped_and_what_it_ended_with_is_not_quoted() {
    let done = wake_note("builder", AgentState::Done, Some("Notes written")).expect("a helper that is done is told");
    for said in ["Cancelled", "Stopped", "Stopped to send your message"] {
        let note = wake_note("builder", AgentState::Done, Some(said)).expect("a helper that was stopped is told");
        assert_ne!(note, done, "{said}: not the note of a helper that finished");
        assert!(!note.contains(QUOTES), "{said}: what it ended with is no answer to quote: {note}");
        assert!(!note.contains("Cancelled"), "{said}: the word of the protocol is not shown: {note}");
        // The row of the report says it as the note does, in the same order of words.
        assert_eq!(format!("builder{}", report_after_name(AgentState::Done, Some(said)).unwrap()), note, "{said}");
        assert_eq!(format!("builder{}", wake_after_name(AgentState::Done, Some(said)).unwrap()), note, "{said}");
    }
}

#[test]
fn the_reason_that_a_stop_gave_is_kept_and_the_words_of_a_helper_that_finished_or_failed_are_quoted_as_before() {
    let note = wake_note("builder", AgentState::Done, Some("Stopped: out of tokens")).unwrap();
    assert!(note.contains("out of tokens"), "{note}");
    assert!(!note.contains(QUOTES), "{note}");
    let finished = wake_note("docs", AgentState::Done, Some("Notes written")).unwrap();
    assert!(finished.contains("Notes written") && finished.contains(QUOTES), "{finished}");
    let failed = wake_note("fixer", AgentState::Error, Some("Cancelled by the proxy")).unwrap();
    assert!(failed.contains("Cancelled by the proxy"), "{failed}");
}
