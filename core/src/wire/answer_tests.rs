//! What a status that says an agent is done keeps of its answer (fix182, t2, b717): the words of the answer, found by the one function that says
//! which line of an answer is its first (`facts::plain_lines`), and not the answer's lines run into one (`tidy_message`), which kept the markup
//! of a table that the answer began with and showed it in the head's grey line, the rail and the overview.

use super::*;
use crate::testkit::hostile;

/// An answer as Claude Code wrote it for the owner (b717's picture): a heading, a table, then the words that say what was found.
const TABLE_FIRST: &str = "| File | Size |\n|---|---:|\n| fix181_agents_by_hand.md | 11,311 B |\n| build129.md | 6,960 B |\n\nThe biggest is fix181_agents_by_hand.md.";

#[test]
fn an_answer_that_began_with_a_table_is_kept_as_its_words_and_not_as_the_markup_of_the_table() {
    assert_eq!(tidy_answer(TABLE_FIRST).as_deref(), Some("The biggest is fix181_agents_by_hand.md."));
    // What tidy_message keeps of it is what the picture showed.
    assert!(tidy_message(TABLE_FIRST).unwrap().starts_with("| File | Size | |---|---:|"));
}

#[test]
fn the_lines_that_say_words_are_run_into_one_and_cut_as_any_message_is() {
    let answer = "## Result\n\n- Built the app\n- Ran the tests\n\n```sh\ncargo test\n```\n\n**All** green.";
    assert_eq!(tidy_answer(answer).as_deref(), Some("Result Built the app Ran the tests All green."));
    let long = format!("| a | b |\n|---|---|\n| 1 | 2 |\n\n{}", "word ".repeat(400));
    let kept = tidy_answer(&long).expect("words");
    assert!(kept.chars().count() <= MAX_MESSAGE, "cut to what a message may be: {}", kept.chars().count());
    assert!(kept.ends_with('\u{2026}') && kept.starts_with("word word"), "{kept}");
}

#[test]
fn an_answer_with_no_words_has_no_message() {
    for answer in ["", "   \n\n", "| a | b |\n|---|---|\n| 1 | 2 |", "```text\ncode only\n```", "---\n***", "- \n1.\n- [ ]"] {
        assert_eq!(tidy_answer(answer), None, "{answer:?}");
    }
}

#[test]
fn only_a_status_that_says_it_is_done_keeps_the_words_of_an_answer() {
    // A question, a failure and a step are kept as said, in one line: the lines of a question are all of it.
    let asked = "Run this?\n1. yes\n2. no";
    for state in [Some(AgentState::Waiting), Some(AgentState::Working), Some(AgentState::Error), None] {
        assert_eq!(tidy_said(state, asked).as_deref(), Some("Run this? 1. yes 2. no"), "{state:?}");
        assert_eq!(tidy_said(state, TABLE_FIRST), tidy_message(TABLE_FIRST), "{state:?}");
    }
    assert_eq!(tidy_said(Some(AgentState::Done), asked).as_deref(), Some("Run this? yes no"));
    assert_eq!(tidy_said(Some(AgentState::Done), TABLE_FIRST), tidy_answer(TABLE_FIRST));
}

#[test]
fn the_words_of_an_answer_are_cut_between_whole_clusters() {
    hostile::each_cluster_at_the_cut(MAX_MESSAGE - 1, "tail", |what, line, kept| {
        assert_eq!(tidy_answer(line), Some(format!("{kept}\u{2026}")), "{what}");
        assert_eq!(tidy_answer(&format!("| h |\n|---|\n| 1 |\n\n{line}")), Some(format!("{kept}\u{2026}")), "{what}, after a table");
    });
}

#[test]
fn an_answer_as_long_as_a_book_is_not_read_to_its_end() {
    // Each of the lines is a word of its own: the first hundred and sixty letters are all that a message holds, and the rest is not read.
    let book = "word\n".repeat(2_000_000);
    let started = std::time::Instant::now();
    let kept = tidy_answer(&book).expect("words");
    assert!(kept.chars().count() <= MAX_MESSAGE);
    assert!(started.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(2)), "the book was read to its end: {:?}", started.elapsed());
}
