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

#[test]
fn replay_and_progress_before_a_request_are_not_final_answers() {
    let mut rows = vec![user("previous"), said("older"), user("current"), said("progress")];
    assert_eq!(last_turn(&rows, rows.len()).outcome(&rows).0, None);
    let request = |ok: Option<bool>| Item::Ask(Box::new(chat::Ask {
        id: 1,
        what: chat::AskKind::Permission,
        title: String::new(),
        details: Vec::new(),
        offers: Vec::new(),
        shape: Default::default(),
        answer: ok.map(|ok| chat::Answer { label: None, ok }),
    }));
    for answer in [None, Some(false), Some(true)] {
        rows.truncate(4);
        rows.extend([request(answer), footer(How::Fine)]);
        assert_eq!(last_turn(&rows, 2).outcome(&rows), (Some(How::Stopped), None));
        rows.insert(5, said("final"));
        let expected = if answer == Some(true) { (Some(How::Fine), words("final")) } else { (Some(How::Stopped), None) };
        assert_eq!(last_turn(&rows, 2).outcome(&rows), expected);
    }
}

#[test]
fn a_new_silent_turn_cannot_claim_a_previous_result() {
    let rows = [user("first"), said("answer"), footer(How::Fine), user("second"), said(" "), footer(How::Fine)];
    assert_eq!(last_turn(&rows, 0).outcome(&rows), (Some(How::Stopped), None));
}

#[test]
fn a_missing_boundary_does_not_transfer_an_answer_to_the_next_request() {
    let rows = [user("first"), said("answer"), user("second"), footer(How::Fine)];
    assert_eq!(last_turn(&rows[..3], 0).outcome(&rows[..3]), (None, None));
    assert_eq!(last_turn(&rows, 0).outcome(&rows), (Some(How::Stopped), None));
}

#[test]
fn a_clean_silent_follow_up_has_its_own_completion_but_no_inherited_words() {
    let rows = [user("first"), said("answer"), footer(How::Fine), user("second"), footer(How::Fine)];
    assert_eq!(last_turn(&rows, 0).outcome(&rows), (Some(How::Fine), None));
}

#[test]
fn an_error_overrides_a_clean_footer_only_in_its_own_turn() {
    let incident = |error| Item::Failure(chat::Failure {
        id: "incident".into(), revision: 1, kind: Default::default(), error,
        title: String::new(), details: String::new(), actions: Vec::new(),
    });
    let mut rows = vec![user("work"), said("progress"), footer(How::Fine), incident(true)];
    assert_eq!(last_turn(&rows, 0).outcome(&rows), (Some(How::Failed), None));
    rows.extend([user("retry"), incident(false), said("result"), footer(How::Fine)]);
    assert_eq!(last_turn(&rows, 0).outcome(&rows), (Some(How::Fine), words("result")));
}

#[test]
fn restored_footers_cannot_finish_a_live_operation() {
    for how in [How::Stopped, How::Failed, How::Fine] {
        let mut rows = vec![user("inspect"), said("cached"), footer(how)];
        let history = rows.len();
        assert_eq!(last_turn(&rows, history).outcome(&rows), (None, None));
        rows.extend([waiting("later"), note()]);
        assert_eq!(last_turn(&rows, history).outcome(&rows), (None, None));
        rows.extend([user("resume"), said("verified"), footer(How::Fine)]);
        assert_eq!(last_turn(&rows, history).outcome(&rows), (Some(How::Fine), words("verified")));
    }
}
