//! What the line of a run says, as words (b2499 and b2111). The drawing is in `window_tests/closed_line_words.rs`, the title of the stamp that says the time of the turn
//! is in `window_tests/turn_time_title.rs`.

use super::*;

fn command(id: &str, title: &str, kind: &str) -> Item {
    Item::Tool(Tool { id: id.into(), title: title.into(), kind: kind.into(), state: ToolState::Done, details: Vec::new(), whole: Vec::new(), parent: None, agent: None, args: None, purpose: None })
}

/// A turn of a read and two commands, and what the agent said at its end: the run is the items 1 to 3.
fn a_run_of_three() -> Vec<Item> {
    vec![
        Item::User { text: "go".into(), queued: false, files: Vec::new() },
        command("a", "Read src/lib.rs", "read"),
        command("b", "Run cargo build", "execute"),
        command("c", "Run cargo test", "execute"),
        Item::Said("Done.".into()),
        Item::Footer { how: How::Fine, words: String::new(), secs: 7 },
    ]
}

#[test]
fn the_line_of_a_run_says_what_was_done_and_not_the_time_of_the_turn_shut_or_open() {
    let items = a_run_of_three();
    let words = |tell_took, worked, took| rows::fold_words_of_run_in(&items, 1, 3, tell_took, worked, took, |_| false).0;
    // The time of the turn is told to the line and is not in it: it is the title of the stamp under the answer (b2499, as Cursor 3.30 words each batch of a finished turn).
    assert_eq!(words(false, Some(7), None), "Explored 1 file, ran 2 commands");
    assert_eq!(words(false, None, None), "Explored 1 file, ran 2 commands", "a turn whose time is not told says the same");
    assert_eq!(words(false, Some(7), Some(14)), "Explored 1 file, ran 2 commands", "and so does a Thread that shows every call, whatever its calls took");
}

#[test]
fn a_line_that_has_no_words_says_the_time_of_the_turn_for_a_line_has_to_say_something() {
    // A slice that holds no call is a run with nothing to count: the time is the one thing there is to say, and none is nothing.
    let items = a_run_of_three();
    assert_eq!(rows::fold_words_of_run_in(&items, 4, 1, false, Some(7), None, |_| false).0, "Worked for 7s");
    assert_eq!(rows::fold_words_of_run_in(&items, 4, 1, false, None, None, |_| false).0, "");
}

#[test]
fn a_grouped_line_says_how_long_its_calls_took_after_the_words_once_they_took_a_second() {
    let items = a_run_of_three();
    let words = |took| rows::fold_words_of_run_in(&items, 1, 3, true, None, took, |_| false).0;
    assert_eq!(words(Some(14)), "Explored 1 file, ran 2 commands \u{b7} 14s");
    assert_eq!(words(Some(75)), "Explored 1 file, ran 2 commands \u{b7} 1m 15s", "the time is said as the rows say theirs");
    assert_eq!(words(Some(1)), "Explored 1 file, ran 2 commands \u{b7} 1s");
    assert_eq!(words(Some(0)), "Explored 1 file, ran 2 commands", "calls that took less than a second say nothing of it");
    assert_eq!(words(None), "Explored 1 file, ran 2 commands", "nor do calls that were never seen at work");
}
