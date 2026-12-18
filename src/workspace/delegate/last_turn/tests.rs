//! The last turn of a Thread as its rows say it (`last_turn`): a Thread that holds more than one turn, a turn that was begun and has no footer, a session that was told again, a message that waits, and
//! what the window puts under a footer. Rows only: no window, no agent.

use super::*;

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn waiting(text: &str) -> Item {
    Item::User { text: text.into(), queued: true, files: Vec::new() }
}

fn said(text: &str) -> Item {
    Item::Said(text.into())
}

fn footer(how: How) -> Item {
    Item::Footer { how, words: String::new(), secs: 1 }
}

fn note() -> Item {
    Item::Note { text: "Continued with Codex".into(), bad: false }
}

fn checkpoint() -> Item {
    Item::Checkpoint { turn: 1, scope: String::new(), root: String::new(), files: 2 }
}

/// What a look asks of the rows: how the last turn came out, and what it said.
fn look(items: &[Item], history: usize) -> (Option<How>, Option<String>) {
    let turn = last_turn(items, history);
    (turn.how, turn.said(items))
}

fn words(text: &str) -> Option<String> {
    Some(text.to_string())
}

#[test]
fn a_turn_that_ended_is_ended_by_its_own_footer_and_says_its_own_words() {
    let rows = [user("go"), said("A: three inputs fail"), footer(How::Fine)];
    assert_eq!(look(&rows, 0), (Some(How::Fine), words("A: three inputs fail")));
    assert_eq!(last_turn(&rows, 0).from, 0);
}

#[test]
fn the_footer_of_a_turn_before_is_no_end_of_a_turn_that_the_agent_took_after_it() {
    let rows = [user("go"), said("A: three inputs fail"), footer(How::Fine), user("and the long one too"), said("B: half way")];
    assert_eq!(look(&rows, 0), (None, words("B: half way")), "begun and with no footer of its own: it is not over, and the words are its own");
    assert_eq!(last_turn(&rows, 0).from, 3);
}

#[test]
fn the_words_of_a_turn_before_are_not_the_words_of_one_that_said_nothing() {
    let begun = [user("go"), said("A: three inputs fail"), footer(How::Fine), user("and the long one too")];
    assert_eq!(look(&begun, 0), (None, None));
    for how in [How::Fine, How::Failed, How::Stopped] {
        let mut rows = begun.to_vec();
        rows.push(footer(how));
        assert_eq!(look(&rows, 0), (Some(how), None), "a turn that ended {how:?} and said nothing");
    }
}

#[test]
fn what_the_last_footer_ends_is_the_turn_after_the_footer_before_it() {
    let rows = [
        user("go"),
        said("A: three inputs fail"),
        footer(How::Fine),
        user("and the long one too"),
        said("B: it was cut"),
        footer(How::Stopped),
        user("once more"),
        said("C: it broke"),
        footer(How::Failed),
    ];
    assert_eq!(look(&rows[..6], 0), (Some(How::Stopped), words("B: it was cut")));
    assert_eq!(last_turn(&rows[..6], 0).from, 3);
    assert_eq!(look(&rows, 0), (Some(How::Failed), words("C: it broke")));
    assert_eq!(last_turn(&rows, 0).from, 6);
}

#[test]
fn a_message_that_waits_begins_no_turn() {
    let rows = [user("go"), said("A: three inputs fail"), footer(How::Fine), waiting("and the long one too")];
    assert_eq!(look(&rows, 0), (Some(How::Fine), words("A: three inputs fail")), "the turn that ended is told as it ended: what waits has not begun");
}

#[test]
fn words_after_a_footer_and_what_the_window_puts_under_it_belong_to_the_turn_that_it_ended() {
    let late = [user("go"), said("A: three inputs fail"), footer(How::Fine), said("A: and one more thing")];
    assert_eq!(look(&late, 0), (Some(How::Fine), words("A: and one more thing")));
    let under = [user("go"), said("A: three inputs fail"), footer(How::Fine), note(), checkpoint()];
    assert_eq!(look(&under, 0), (Some(How::Fine), words("A: three inputs fail")), "a note and a checkpoint are no turn");
}

#[test]
fn a_session_told_again_has_no_footer_and_its_last_turn_is_what_follows_the_last_message_in_it() {
    let told = [user("go"), said("A: partial"), user("and the long one too"), said("B: half way")];
    assert_eq!(look(&told, 4), (None, words("B: half way")));
    let cut = [user("go"), said("A: partial"), user("and the long one too")];
    assert_eq!(look(&cut, 3), (None, None), "the last turn said nothing: the words of the one before it are not its words");
    assert_eq!(look(&[said("hello")], 1), (None, words("hello")), "no message of the person's is in it: it is one turn");
}

#[test]
fn a_turn_lived_after_a_session_told_again_says_only_its_own_words() {
    let ended = [user("go"), said("an earlier word"), user("and the long one too"), footer(How::Fine)];
    assert_eq!(look(&ended, 2), (Some(How::Fine), None));
    assert_eq!(last_turn(&ended, 2).from, 2);
    let begun = [user("go"), said("an earlier word"), user("and the long one too")];
    assert_eq!(look(&begun, 2), (None, None));
    assert_eq!(last_turn(&begun, 2).from, 2);
}

#[test]
fn blank_words_are_no_words_and_rows_that_are_not_there_are_no_trouble() {
    assert_eq!(look(&[user("go"), said("  \n"), footer(How::Fine)], 0), (Some(How::Fine), None));
    assert_eq!(look(&[], 0), (None, None));
    assert_eq!(look(&[user("go")], 9), (None, None), "a count of replayed rows that is past the rows");
}
