//! The Stop of a Thread with a side card open (`night_thread_interactions`). The card is a Thread of its own with an agent of its own, so a Stop
//! of the Thread that works under it is the Thread's alone, as the Escape and the Control-C of the card are the card's alone (`side.rs`).

use super::*;

#[gpui_kit::test]
fn the_stop_of_the_thread_that_works_asks_once_and_leaves_the_card_and_the_turn_of_the_side_as_they_were(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    side_hears(cx, &standing, hello("s2"));
    side_hears(cx, &standing, vec![message("q"), Event::Started, Event::Working { doing: None, secs: 0 }]);
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[message("and now?"), Event::Started, Event::Working { doing: None, secs: 0 }], cx);
            cx.notify();
        })
    });
    drawn(cx, handle, &view, 860.0, 700.0);
    let side_was = phase(cx, &view);
    assert!(side_was.is_some(), "the card has a turn of its own");
    forget_told();
    cx.update(|cx| view.update(cx, |view, cx| view.press_stop(cx)));
    assert_eq!(said_so(), [Input::Cancel], "one stop, and it is the Thread's: the side's own would be a second");
    assert!(cx.update(|cx| view.read(cx).side_is_open()), "the card stays");
    assert_eq!(phase(cx, &view), side_was, "and what the side was doing is as it was");
    // A press again before the agent says that it stops is no second Stop: a second one leaves a program that does not stop.
    cx.update(|cx| view.update(cx, |view, cx| view.press_stop(cx)));
    assert_eq!(said_so(), [Input::Cancel], "the second press says nothing");
    // The Thread's turn ends as stopped, and the card is still beside it with the side's turn.
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Done { how: How::Stopped, words: String::new(), secs: 1 }], cx);
            cx.notify();
        })
    });
    assert!(cx.update(|cx| view.read(cx).side_is_open()), "the card is there when the Thread's turn has ended");
    assert_eq!(phase(cx, &view), side_was, "with the side's turn");
}
