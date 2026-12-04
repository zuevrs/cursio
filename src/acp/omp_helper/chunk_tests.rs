//! The pieces of a helper's words that its agent tells as chunks (`Words::chunk`): the block that they make, what ends it, and what bounds it. omp tells whole blocks and has its own path (`Words::event`).

use super::*;

/// What a list of updates made as rows says: the kind of each row and its words, joined by a line break.
fn said(updates: &[Value]) -> Vec<(String, String)> {
    updates
        .chunks(2)
        .map(|pair| {
            let kind = pair[0]["kind"].as_str().unwrap_or_default().to_string();
            let text = pair[1]["content"][0]["content"]["text"].as_str().unwrap_or_default().to_string();
            (kind, text)
        })
        .collect()
}

fn row(kind: &str, text: &str) -> (String, String) {
    (kind.to_string(), text.to_string())
}

#[test]
fn the_pieces_of_one_block_are_one_row_that_the_end_of_the_helper_tells() {
    let mut words = Words::default();
    assert!(words.chunk("h", "card", true, None, "The user ").is_empty(), "a block that is being said is not rows yet");
    assert!(words.chunk("h", "card", true, None, "wants it.").is_empty());
    assert_eq!(words.saying(), vec!["h".to_string()]);
    assert_eq!(said(&words.end("h", "card")), vec![row(HELPER_THOUGHT, "The user wants it.")]);
    assert!(words.saying().is_empty(), "what was said is said once");
    assert!(words.end("h", "card").is_empty());
}

#[test]
fn another_kind_ends_the_block_that_was_open_and_begins_the_next() {
    let mut words = Words::default();
    assert!(words.chunk("h", "card", true, None, "Let me look.").is_empty());
    let told = words.chunk("h", "card", false, None, "alpha ");
    assert_eq!(said(&told), vec![row(HELPER_THOUGHT, "Let me look.")], "the thought is told when the answer begins");
    words.chunk("h", "card", false, None, "one");
    assert_eq!(said(&words.end("h", "card")), vec![row(HELPER_TEXT, "alpha one")]);
}

#[test]
fn another_message_ends_the_block_and_a_chunk_that_names_none_goes_on_with_the_one_that_is_open() {
    let mut words = Words::default();
    words.chunk("h", "card", false, Some("m1"), "first ");
    // The same message, and one that names none: the same block.
    words.chunk("h", "card", false, Some("m1"), "message");
    words.chunk("h", "card", false, None, ", go on");
    let told = words.chunk("h", "card", false, Some("m2"), "second");
    assert_eq!(said(&told), vec![row(HELPER_TEXT, "first message, go on")]);
    assert_eq!(said(&words.end("h", "card")), vec![row(HELPER_TEXT, "second")]);
}

#[test]
fn a_block_that_began_with_no_message_takes_the_first_one_that_a_chunk_names() {
    let mut words = Words::default();
    words.chunk("h", "card", false, None, "one ");
    words.chunk("h", "card", false, Some("m1"), "two ");
    // It is m1 now: a chunk of m1 is the same block, and one of m2 is not.
    words.chunk("h", "card", false, Some("m1"), "three");
    let told = words.chunk("h", "card", false, Some("m2"), "four");
    assert_eq!(said(&told), vec![row(HELPER_TEXT, "one two three")]);
}

#[test]
fn two_helpers_keep_their_own_blocks() {
    let mut words = Words::default();
    words.chunk("a", "card-a", false, None, "from a");
    words.chunk("b", "card-b", false, None, "from b");
    let mut open = words.saying();
    open.sort();
    assert_eq!(open, vec!["a".to_string(), "b".to_string()]);
    let told = words.end("b", "card-b");
    assert_eq!(told[0]["parentToolCallId"], "card-b");
    assert_eq!(said(&told), vec![row(HELPER_TEXT, "from b")]);
    assert_eq!(said(&words.end("a", "card-a")), vec![row(HELPER_TEXT, "from a")]);
}

#[test]
fn a_chunk_with_nothing_in_it_says_nothing_and_a_helper_that_never_spoke_has_nothing_to_end() {
    let mut words = Words::default();
    assert!(words.chunk("h", "card", false, None, "").is_empty());
    assert!(words.end("h", "card").is_empty());
    assert!(words.end("nobody", "card").is_empty());
}

#[test]
fn a_message_that_never_ends_is_kept_to_a_bound_and_a_helper_that_talks_for_ever_is_given_a_bounded_number_of_rows() {
    // Hostile: one message past its bound stops growing, and 250 messages are 200 rows and one line that says the rest are left out.
    let mut words = Words::default();
    let piece = "word ".repeat(1000);
    for _ in 0..(MOST_MESSAGE / piece.len() + 20) {
        words.chunk("h", "card", false, Some("m"), &piece);
    }
    let kept = words.helpers["h"].open.as_ref().map(|open| open.text.len()).unwrap_or_default();
    assert!(kept <= MOST_MESSAGE, "{kept}");
    words.end("h", "card");

    let mut words = Words::default();
    let mut told = Vec::new();
    for at in 0..250 {
        told.extend(words.chunk("h", "card", false, Some(&format!("m{at}")), "a word"));
    }
    told.extend(words.end("h", "card"));
    let rows = said(&told);
    assert_eq!(rows.iter().filter(|(kind, _)| kind == HELPER_TEXT).count(), MOST_ROWS, "{}", rows.len());
    assert_eq!(rows.iter().filter(|(kind, _)| kind == HELPER_NOTE).count(), 1, "the card is told once that more are left out");
}
