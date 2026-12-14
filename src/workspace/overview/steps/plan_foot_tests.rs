//! The foot of a card of the Board says how far the plan of its agent has come where the agent is a Thread with a plan at work (`Working for 4m · Plan 3/7`),
//! and says what it said before for every other card. The words are the plain function `foot_with_plan`; the card that has them is
//! `trays_plan_tests.rs`.

use super::super::Column;
use super::*;
use crate::rail::Look;

#[test]
fn a_thread_with_a_plan_at_work_says_how_far_it_has_come_after_how_long_it_has_been_so() {
    let running = foot_words(Column::Working, Some(Look::Working), Some(240)).expect("words");
    // MENDED to the new fact (the one way to say Working): the words before the plan are `Working for`, and were `running`.
    assert_eq!(foot_with_plan(running, Some((3, 7))), "Working for 4m \u{b7} Plan 3/7");
    // Whatever the foot says, the plan follows it: a card that asks, one that failed and one that is done. (MENDED to the new fact: `Waiting for` and `Stopped` begin with a capital.)
    let asks = foot_words(Column::NeedsInput, Some(Look::Waiting), Some(240)).expect("words");
    assert_eq!(foot_with_plan(asks, Some((0, 2))), "Waiting for 4m \u{b7} Plan 0/2");
    let failed = foot_words(Column::ReviewReady, Some(Look::Error), Some(125)).expect("words");
    assert_eq!(foot_with_plan(failed, Some((6, 7))), "Stopped 2m ago \u{b7} Plan 6/7");
}

#[test]
fn the_plan_is_worded_as_the_chip_over_the_field_words_it() {
    for (done, of) in [(0, 1), (3, 7), (11, 12)] {
        let chip = crate::chat::Progress { item: 0, done, of, doing: None }.words();
        assert_eq!(foot_with_plan("Working for 4m".to_string(), Some((done, of))), format!("Working for 4m \u{b7} {chip}"));
    }
}

#[test]
fn a_card_with_no_plan_says_what_it_said_in_every_column_and_look() {
    for column in Column::ALL {
        for look in [None, Some(Look::Working), Some(Look::Waiting), Some(Look::Done), Some(Look::Error), Some(Look::Idle)] {
            for secs in [None, Some(2), Some(300), Some(7200)] {
                let words = foot_words(column, look, secs).unwrap_or_default();
                assert_eq!(foot_with_plan(words.clone(), None), words, "{} {look:?} {secs:?}", column.label());
            }
        }
    }
}

#[test]
fn a_foot_with_no_words_is_not_given_a_plan_alone() {
    assert_eq!(foot_with_plan(String::new(), Some((1, 2))), "");
}
