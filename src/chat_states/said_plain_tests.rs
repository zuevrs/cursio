//! What the card of a failure tells of its words (b2587, as Cursor's card has its second line): a line that is a sentence is read as one, and a dump is not; and what was being done
//! is told in words that name no file. The strings are written here; no agent is run.

use super::{doing_line, reads_as_a_sentence};

#[test]
fn a_line_that_is_a_sentence_is_read_as_one() {
    for line in [
        "Your credit balance is too low to access the API.",
        "The model is overloaded right now, try again in a moment.",
        "This request was blocked.",
        "  Is the service up?  ",
    ] {
        assert!(reads_as_a_sentence(line), "{line:?}");
    }
}

#[test]
fn a_dump_a_path_or_a_word_that_is_no_sentence_is_not() {
    for line in [
        "",
        "Overloaded",
        "Overloaded.",
        "connect ECONNREFUSED 127.0.0.1:8790",
        "API Error: 529 {\"type\":\"error\",\"error\":{\"type\":\"overloaded_error\"}}.",
        "Could not open /Users/example/.omp/agent/sessions/x.jsonl.",
        "The first line.\nThe second line.",
        "at Object.<anonymous> (index.js:10:5).",
        "The key=value pair is wrong here.",
        "Run `cursio doctor` to see why.",
        "See [the page] for the rest.",
    ] {
        assert!(!reads_as_a_sentence(line), "{line:?}");
    }
}

#[test]
fn what_was_being_done_is_told_for_a_session_asked_for_again_and_for_a_new_thread_and_names_no_file() {
    let (back, new) = (doing_line(true), doing_line(false));
    assert_ne!(back, new, "the two are not the same words");
    for line in [&back, &new] {
        assert!(!line.is_empty() && !line.contains('/') && !line.contains('~') && !line.contains(".omp"), "{line:?}");
    }
}
