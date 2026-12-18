//! How long a spoken conversation has gone, as the window gives it to the strip: from the beginning in whole seconds, and stopped where the conversation was over. The clock is the test's, so a
//! second is exactly a second; nothing is heard or said aloud.

use super::*;

#[gpui_kit::test]
fn the_strip_is_told_how_long_the_conversation_has_gone_and_the_clock_stops_where_it_was_over(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.begin(cx, false);
    assert_eq!(s.model(cx).elapsed, Some(Duration::ZERO), "it has begun and no time has gone");
    s.at(cx, 75_400);
    assert_eq!(s.model(cx).elapsed, Some(Duration::from_secs(75)), "whole seconds, from the beginning");
    // The Thread is closed at 75.4 s: the conversation is over, and what the strip says stays where it was.
    ask(cx, &s.o, |shell, window, cx| {
        shell.local().update(cx, |workspace, cx| workspace.close_pane_of_test(PANE, window, cx));
    });
    s.at(cx, 76_900);
    assert!(matches!(s.phase(cx), Phase::Ended(End::ThreadClosed)), "{:?}", s.phase(cx));
    s.at(cx, 150_000);
    assert_eq!(s.model(cx).elapsed, Some(Duration::from_secs(75)), "a conversation that is over does not go on counting: it stays at the moment that the Thread was closed");
}

#[gpui_kit::test]
fn the_first_conversation_has_no_clock_until_it_begins(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", false);
    s.begin(cx, false);
    assert_eq!(s.model(cx).elapsed, None, "the explanation is not a conversation yet");
    s.press(cx, 1000, CallPanelEvent::Begin);
    s.at(cx, 4000);
    assert_eq!(s.model(cx).elapsed, Some(Duration::from_secs(3)), "and its time is counted from the press on Start");
}
