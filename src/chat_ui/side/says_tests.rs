//! What the card of a side says in each state (`build245_side_ask_states`), as data: the words of the field and the button at its end, and when the
//! answer is on its way, has begun, or is over.

use super::phase::Phase;
use super::says::*;
use crate::chat::{How, Item};

fn facts(went: bool, queued: bool, words: bool, stopping: bool) -> Facts {
    Facts { went, open: false, queued, words, stopping }
}

fn user(text: &str, queued: bool) -> Item {
    Item::User { text: text.into(), queued, files: Vec::new() }
}

fn footer() -> Item {
    Item::Footer { how: How::Fine, words: String::new(), secs: 2 }
}

#[test]
fn at_rest_the_field_asks_and_the_arrow_is_dim_until_there_are_words() {
    for phase in [Phase::Starting, Phase::Ready] {
        assert_eq!(say(&phase, facts(false, false, false, false)), Say { placeholder: ASK, button: Button::Send { lit: false } }, "{phase:?}");
        assert_eq!(say(&phase, facts(false, false, true, false)), Say { placeholder: ASK, button: Button::Send { lit: true } }, "{phase:?}: words light the arrow");
    }
}

#[test]
fn from_the_press_the_field_waits_and_the_arrow_is_the_square_before_the_program_has_said_a_word() {
    // The phase is still Ready: the program has not said that it works. The card knows that a question went.
    let said = say(&Phase::Ready, facts(true, false, false, false));
    assert_eq!(said, Say { placeholder: WAITING, button: Button::Stop { stopping: false } });
    assert_eq!(WAITING, "Waiting for the answer\u{2026}");
}

#[test]
fn a_side_that_says_it_works_is_busy_whether_or_not_the_card_remembers_the_press() {
    // The side was asked from another door, or the card was drawn again after it forgot: its own word is enough.
    assert!(busy(&Phase::Asking, &facts(false, false, false, false)));
    assert_eq!(say(&Phase::Asking, facts(false, false, false, false)).button, Button::Stop { stopping: false });
}

#[test]
fn a_field_with_words_keeps_the_arrow_while_an_answer_is_on_its_way_because_that_question_waits_its_turn() {
    let said = say(&Phase::Asking, facts(true, false, true, false));
    assert_eq!(said.button, Button::Send { lit: true });
    assert_eq!(said.placeholder, WAITING, "the placeholder is for the empty field; what stands there says what the field does when it is empty");
}

#[test]
fn a_second_question_that_waits_is_said_in_the_placeholder_and_the_square_is_back_once_the_field_is_empty() {
    let said = say(&Phase::Asking, facts(true, true, false, false));
    assert_eq!(said, Say { placeholder: NEXT_WAITS, button: Button::Stop { stopping: false } });
    assert!(NEXT_WAITS.chars().count() <= 22, "it is short, for a field of a card's width: {NEXT_WAITS}");
    // Between two turns the side says nothing works, and the question that waits keeps the card busy.
    assert!(busy(&Phase::Ready, &facts(false, true, false, false)));
}

#[test]
fn a_side_that_is_opening_or_has_failed_is_never_busy_whatever_the_card_remembers() {
    for phase in [Phase::Starting, Phase::Failed("it ended".into())] {
        assert!(!busy(&phase, &Facts { went: true, open: true, queued: true, words: false, stopping: false }), "{phase:?}");
    }
    assert_eq!(say(&Phase::Starting, facts(true, true, false, false)).placeholder, ASK);
}

#[test]
fn the_square_is_the_quieter_one_from_a_press_until_the_answer_is_over() {
    assert_eq!(say(&Phase::Asking, facts(true, false, false, true)).button, Button::Stop { stopping: true });
    assert_eq!(say(&Phase::Ready, facts(false, false, false, true)).button, Button::Send { lit: false }, "the answer is over: no square, whatever was asked");
}

#[test]
fn the_answer_has_begun_at_the_first_word_after_the_last_question_that_is_not_waiting() {
    assert!(!answering(&[]));
    assert!(!answering(&[user("which file?", false)]), "the question alone is no answer");
    assert!(!answering(&[user("which file?", false), Item::Thought("let me look".into())]), "a thought is not a word");
    assert!(answering(&[user("which file?", false), Item::Said("src/main.rs".into())]));
    // The first question was answered and the second is asked: the answer to the second has not begun.
    assert!(!answering(&[user("a", false), Item::Said("one".into()), footer(), user("b", false)]));
    // A question that waits is written after the answer that it waits for: that answer is still the answer.
    assert!(answering(&[user("a", false), Item::Said("one".into()), user("b", true)]));
}

#[test]
fn a_question_that_waits_is_told_by_the_log() {
    assert!(!queued(&[user("a", false)]));
    assert!(queued(&[user("a", false), Item::Said("one".into()), user("b", true)]));
}

#[test]
fn a_turn_that_ended_since_the_question_went_is_told_by_its_footer() {
    let items = vec![user("old", false), Item::Said("answer".into()), footer(), user("new", false), Item::Said("answer".into())];
    // The card pressed when the log had 3 items: the footer at index 2 is the old turn's.
    assert!(!ended_since(&items, 3));
    let mut items = items;
    items.push(footer());
    assert!(ended_since(&items, 3));
    assert!(ended_since(&items, 0));
    assert!(!ended_since(&[], 0));
}

#[test]
fn a_question_that_is_in_the_log_with_no_end_to_its_turn_is_an_open_turn() {
    assert!(!turn_open(&[]));
    assert!(turn_open(&[user("a", false)]), "the program has taken the question and has said nothing else");
    assert!(turn_open(&[user("a", false), Item::Thought("let me look".into()), Item::Said("src".into())]));
    assert!(!turn_open(&[user("a", false), Item::Said("one".into()), footer()]), "the footer ends it");
    assert!(turn_open(&[user("a", false), Item::Said("one".into()), footer(), user("b", false)]), "and the next question opens another");
    assert!(!turn_open(&[user("a", false), Item::Said("one".into()), footer(), user("b", true)]), "a question that waits is not the turn that runs");
}

#[test]
fn a_question_that_went_by_another_door_keeps_the_card_busy_until_the_program_says_it_works() {
    let open = Facts { went: false, open: true, queued: false, words: false, stopping: false };
    assert!(busy(&Phase::Ready, &open));
    assert_eq!(say(&Phase::Ready, open), Say { placeholder: WAITING, button: Button::Stop { stopping: false } });
}

#[test]
fn the_last_question_is_what_try_again_asks_once_more() {
    assert_eq!(last_question(&[]), None);
    assert_eq!(last_question(&[user("a", false), Item::Said("one".into()), footer(), user("b", false)]), Some("b"));
    assert_eq!(last_question(&[user("a", false), Item::Note { text: "boom".into(), bad: true }]), Some("a"));
    assert_eq!(last_question(&[user("  ", false)]), None, "a question of blanks is no question");
}

#[test]
fn a_question_has_a_minute_before_the_card_says_that_there_is_no_answer_yet() {
    assert_eq!(NO_ANSWER_AFTER, std::time::Duration::from_secs(60));
    assert_eq!(NO_ANSWER, "No answer yet");
}
