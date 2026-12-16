//! The words that say that the link is picked up again are no flash: a link that is back before 400 ms is never said (the line of the work stands where it stood, and no pill comes), the word
//! that was read stays until it has stood for 400 ms after the link is back (and the line of the work waits for it, so that two things do not say the work at once), and a break that goes on keeps its
//! word as long as it does. The Thread is told by hand, the link is told as a server tells it (`Terminal::link_is`), and the time is the window's motion clock, moved by the test.

use super::live_line::{at_send, drawn, pass};
use super::*;

/// What a person sees in the last frame of the link and of the work: the pill that says the link is picked up again, and the line that says the agent works.
fn seen(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> (bool, bool) {
    let boxes = drawn(cx, handle, view, 860.0, 900.0);
    (boxes.contains_key("chat-reconnecting-line"), boxes.contains_key("chat-live-line"))
}

fn link(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, up: bool) {
    cx.update_window(handle, |_, _, cx| terminal.update(cx, |terminal, cx| terminal.link_is(up, cx))).expect("the window is open");
}

#[gpui_kit::test]
fn a_link_that_is_back_in_a_blink_says_nothing_and_the_line_of_the_work_stands_where_it_stood(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    drawn(cx, handle, &view, 860.0, 900.0);
    pass(400);
    assert_eq!(seen(cx, handle, &view), (false, true), "the line of the work stands, and the link says nothing");
    link(cx, handle, &terminal, false);
    for at in [0, 100, 100, 100] {
        pass(at);
        assert_eq!(seen(cx, handle, &view), (false, true), "the link is down for under 400 ms: no pill, and the line does not go");
    }
    link(cx, handle, &terminal, true);
    for _ in 0..6 {
        pass(100);
        assert_eq!(seen(cx, handle, &view), (false, true), "and it is back: nothing was said, nothing is taken back");
    }
}

#[gpui_kit::test]
fn a_word_that_was_read_stays_for_400_ms_after_the_link_is_back_and_the_line_of_the_work_comes_when_it_goes(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    drawn(cx, handle, &view, 860.0, 900.0);
    pass(400);
    link(cx, handle, &terminal, false);
    pass(500);
    assert_eq!(seen(cx, handle, &view), (true, false), "the break has gone on for 500 ms: the pill says it, and the line makes way");
    link(cx, handle, &terminal, true);
    assert_eq!(seen(cx, handle, &view), (true, false), "the link is back and the word is held: it is not one that flashes");
    pass(299);
    assert_eq!(seen(cx, handle, &view), (true, false), "a hair before the end of its 400 ms");
    pass(1);
    assert_eq!(seen(cx, handle, &view), (false, false), "the word has stood for 400 ms: it goes, and the line of the work waits its 300 ms from this frame, as it does where the pane came back");
    pass(300);
    assert_eq!(seen(cx, handle, &view), (false, true), "and then the line says the work again");
}

#[gpui_kit::test]
fn a_break_that_goes_on_keeps_its_word_as_long_as_it_does_and_loses_it_with_the_link(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    drawn(cx, handle, &view, 860.0, 900.0);
    pass(400);
    link(cx, handle, &terminal, false);
    for _ in 0..5 {
        pass(1000);
        assert_eq!(seen(cx, handle, &view), (true, false), "the word stays as long as the break does");
    }
    link(cx, handle, &terminal, true);
    assert_eq!(seen(cx, handle, &view), (false, false), "a break that was longer than the hold has nothing left of it when it is over");
    pass(300);
    assert_eq!(seen(cx, handle, &view), (false, true), "and the line of the work is back after its 300 ms");
}
