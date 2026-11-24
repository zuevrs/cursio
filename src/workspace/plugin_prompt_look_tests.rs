//! A card whose question the server ended while the window was cut off (b3897). The server forgets a window with its connection and ends a question that no window can answer; the windows that are left are told
//! that it is over, and the one that was cut off is told nothing, so its card would stay until Esc. While a card is shown the window looks, now and then, at which question the server has open (it asks again, and the
//! server tells the open question to a window that asks): a card that the server does not tell again is gone, and nothing is answered for it.

use super::plugin_prompt::LOOK_EVERY;
use super::plugin_prompt_window_tests::{card, frames, line, open_window, sent, shown, told};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

/// The clock of the window goes on by `by`, and what waited for it runs.
fn time_passes(cx: &mut TestAppContext, handle: AnyWindowHandle, by: Duration) {
    cx.executor().advance_clock(by);
    crate::widgets::advance_clock(by);
    frames(cx, handle);
}

#[gpui_kit::test]
fn a_card_whose_question_the_server_does_not_tell_again_at_the_next_look_is_gone_and_nothing_is_answered(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_window(cx);
    told(cx, handle, &workspace, 7, line());
    assert!(card(cx, &workspace).is_some(), "the question is asked, and the card is there");

    // The question ended on the server while this window was cut off: the window is told nothing of it, and what the server tells at a look is not it. One look asks.
    time_passes(cx, handle, LOOK_EVERY);
    assert_eq!(shown(cx, &workspace), Some(7), "a look that asks leaves the card, the answer is yet to come");
    // The next look has no word of the question to hold the card by.
    time_passes(cx, handle, LOOK_EVERY);
    assert_eq!(shown(cx, &workspace), None, "the server did not tell it again at the look: it is over");
    assert_eq!(card(cx, &workspace), None, "and the card goes with it");
    assert!(sent(cx, &workspace).is_empty(), "nothing is answered for a question that is not there: no answer, and not a `cancelled` either");
}

#[gpui_kit::test]
fn a_card_whose_question_the_server_tells_again_at_each_look_stays_as_it_is_and_goes_when_it_is_not_told(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_window(cx);
    told(cx, handle, &workspace, 7, line());
    // What is typed over the preset line is the card's and a look does not take it away.
    cx.simulate_keystrokes(handle, "x");
    cx.run_until_parked();
    let typed = card(cx, &workspace).expect("the card is open");
    assert!(typed.contains("query \"x\""), "{typed}");

    for look in 1..=4 {
        time_passes(cx, handle, LOOK_EVERY);
        // The server answers the look as it does to a window that asks: the question that is open, which this card shows.
        told(cx, handle, &workspace, 7, line());
        assert_eq!(shown(cx, &workspace), Some(7), "look {look}: the server tells the question, and the card stays");
        assert_eq!(card(cx, &workspace).as_deref(), Some(typed.as_str()), "look {look}: the same card, with what was typed in it");
    }

    // The server stops telling it (it ended): one look asks and the next finds no word.
    time_passes(cx, handle, LOOK_EVERY);
    assert_eq!(shown(cx, &workspace), Some(7));
    time_passes(cx, handle, LOOK_EVERY);
    assert_eq!(shown(cx, &workspace), None);
    assert!(sent(cx, &workspace).is_empty());
}

#[gpui_kit::test]
fn a_question_that_takes_the_card_is_looked_at_on_its_own_and_not_by_the_one_before_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_window(cx);
    told(cx, handle, &workspace, 7, line());
    time_passes(cx, handle, LOOK_EVERY);
    // Another question comes (the server moved on from the old one): its card is its own and it has its whole time before it is looked for.
    told(cx, handle, &workspace, 8, line());
    time_passes(cx, handle, LOOK_EVERY);
    assert_eq!(shown(cx, &workspace), Some(8), "the new question was asked a look ago and is not ended by what the old one had waited");
    told(cx, handle, &workspace, 8, line());
    time_passes(cx, handle, LOOK_EVERY);
    assert_eq!(shown(cx, &workspace), Some(8));
}
