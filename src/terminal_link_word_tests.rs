//! What the Thread says of a link that is picked up again, and when (`Terminal::link_says`): the word comes 400 ms after the break began, stays for 400 ms after the link is back, and a link that is back
//! before anyone could have read it says nothing at all. The windows are of GPUI's test platform; the session is a closed one that the test tells by hand, and the time is the window's own clock,
//! pinned and moved by the test alone (a clock that drifts would put a break of exactly 400 ms a hair over it).
use super::*;
use crate::testkit::steps::wait;
use crate::testkit::wire::pane_info_for_test;
use crate::theme::{Appearance, Theme};
use crate::wire::PaneInfo;
use gpui_kit::{AppContext as _, Entity, TestAppContext};
use std::cell::Cell;
use std::rc::Rc;

fn attached_pane(id: u32, cx: &mut TestAppContext) -> (Session, Entity<Terminal>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let info = PaneInfo { scrollback: 1_000, ..pane_info_for_test(id) };
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &info, palette, cx)));
    session.unregister(id);
    (session, terminal)
}

fn hear(terminal: &Entity<Terminal>, cx: &mut TestAppContext, incoming: Incoming) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.handle_events(vec![incoming], cx)));
}

fn says(terminal: &Entity<Terminal>, cx: &mut TestAppContext) -> Option<LinkWord> {
    cx.update(|cx| terminal.read(cx).link_says())
}

fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

#[gpui_kit::test]
fn the_word_of_a_break_comes_at_400_ms_and_stays_as_long_as_the_break_does(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_session, terminal) = attached_pane(81, cx);
    assert_eq!(says(&terminal, cx), None, "a link that never broke says nothing");
    hear(&terminal, cx, Incoming::Reconnecting);
    assert_eq!(says(&terminal, cx), None, "the break has just begun");
    wait(cx, ms(399));
    assert_eq!(says(&terminal, cx), None);
    wait(cx, ms(1));
    assert_eq!(says(&terminal, cx), Some(LinkWord::Mending), "its word is due");
    wait(cx, Duration::from_secs(30));
    assert_eq!(says(&terminal, cx), Some(LinkWord::Mending), "and stays as long as the break does");
    hear(&terminal, cx, Incoming::Reconnected);
    assert_eq!(says(&terminal, cx), None, "a break that was longer than the hold has nothing left of it when it is over");
}

#[gpui_kit::test]
fn a_link_that_is_back_before_the_word_is_due_never_says_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_session, terminal) = attached_pane(82, cx);
    for over in [0, 100, 300, 399, 400] {
        hear(&terminal, cx, Incoming::Reconnecting);
        wait(cx, ms(over));
        hear(&terminal, cx, Incoming::Reconnected);
        for _ in 0..12 {
            assert_eq!(says(&terminal, cx), None, "a break of {over} ms is no word");
            wait(cx, ms(100));
        }
    }
}

#[gpui_kit::test]
fn a_word_that_came_stays_until_it_has_stood_for_400_ms(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_session, terminal) = attached_pane(83, cx);
    hear(&terminal, cx, Incoming::Reconnecting);
    wait(cx, ms(500));
    assert_eq!(says(&terminal, cx), Some(LinkWord::Mending));
    hear(&terminal, cx, Incoming::Reconnected);
    assert_eq!(says(&terminal, cx), Some(LinkWord::Mending), "the link is back after the word came: it is held");
    wait(cx, ms(299));
    assert_eq!(says(&terminal, cx), Some(LinkWord::Mending), "a hair before the end of its 400 ms");
    wait(cx, ms(1));
    assert_eq!(says(&terminal, cx), None, "it has stood for 400 ms: it goes");
    wait(cx, Duration::from_secs(5));
    assert_eq!(says(&terminal, cx), None, "and nothing brings it back");
}

#[gpui_kit::test]
fn a_try_that_fails_and_is_made_again_is_one_break_on_the_clock_of_the_first(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_session, terminal) = attached_pane(84, cx);
    hear(&terminal, cx, Incoming::Reconnecting);
    wait(cx, ms(300));
    hear(&terminal, cx, Incoming::Reconnecting);
    assert_eq!(says(&terminal, cx), None, "a second try does not begin the clock again");
    wait(cx, ms(100));
    assert_eq!(says(&terminal, cx), Some(LinkWord::Mending), "400 ms from the first try");
}

#[gpui_kit::test]
fn a_server_that_is_gone_is_said_at_once_and_a_link_that_comes_and_goes_does_not_blink_the_word(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_session, terminal) = attached_pane(85, cx);
    hear(&terminal, cx, Incoming::Lost);
    assert_eq!(says(&terminal, cx), Some(LinkWord::Lost), "news the moment it is true, with no word to wait for");
    hear(&terminal, cx, Incoming::Reconnected);
    assert_eq!(says(&terminal, cx), None);
    // A break whose word was read, that is mended and breaks again inside the hold: the word is the same one.
    hear(&terminal, cx, Incoming::Reconnecting);
    wait(cx, ms(450));
    hear(&terminal, cx, Incoming::Reconnected);
    wait(cx, ms(100));
    hear(&terminal, cx, Incoming::Reconnecting);
    assert_eq!(says(&terminal, cx), Some(LinkWord::Mending), "the word of the break that was mended a moment ago is still up");
}

#[gpui_kit::test]
fn a_pane_that_is_told_by_hand_that_it_reconnects_says_so_at_once(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_session, terminal) = attached_pane(86, cx);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.reconnecting = true));
    assert_eq!(says(&terminal, cx), Some(LinkWord::Mending), "nothing wrote down when it began, so nothing says that it is young");
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.lost = true));
    assert_eq!(says(&terminal, cx), Some(LinkWord::Mending), "a server that is gone and tried again is still being picked up");
}

#[gpui_kit::test]
fn the_pane_is_drawn_again_when_its_word_is_due_and_when_its_hold_is_over(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_session, terminal) = attached_pane(87, cx);
    let drawn = Rc::new(Cell::new(0_usize));
    let counted = drawn.clone();
    cx.update(|cx| cx.observe(&terminal, move |_, _| counted.set(counted.get() + 1)).detach());
    hear(&terminal, cx, Incoming::Reconnecting);
    let began = drawn.get();
    wait(cx, ms(399));
    assert_eq!(drawn.get(), began, "nothing to draw before the word is due");
    wait(cx, ms(1));
    assert!(drawn.get() > began, "the word is due: the pane is drawn again");
    wait(cx, ms(100));
    hear(&terminal, cx, Incoming::Reconnected);
    let mended = drawn.get();
    wait(cx, ms(299));
    assert_eq!(drawn.get(), mended, "the word is held: nothing to draw yet");
    wait(cx, ms(1));
    assert!(drawn.get() > mended, "the hold is over: the pane is drawn again, and the word goes");
}
