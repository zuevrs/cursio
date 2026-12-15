//! The quiet word `Copy details` on the card of a start that failed and on the band of a Thread that ended says `Copied` for a moment after the press, as every button that copies
//! does, and goes back by itself. What is read is when the sign is up (`says_copied`) and which word the card asks for (`States::copy_word`, the call that draws it): no size, colour
//! or gap is pinned.

use super::window_tests::{Room, click, room, room_of, spots};
use super::*;
use crate::chat::Event;
use gpui_kit::TestAppContext;
use std::time::{Duration, Instant};

#[test]
fn the_word_says_copied_from_the_press_until_the_time_of_the_buttons_that_copy_is_up_and_not_after() {
    let (then, time) = (Instant::now(), widgets::Dur::CONFIRM);
    assert!(says_copied(Some(then), then), "at the press");
    assert!(says_copied(Some(then), then + time / 2), "half way");
    assert!(says_copied(Some(then), then + time - Duration::from_millis(1)), "a moment before its time is up");
    assert!(!says_copied(Some(then), then + time), "when its time is up it is down");
    assert!(!says_copied(None, then), "where nothing was pressed it was never up");
}

/// The word `name` of `room` is pressed: it copies, says `Copied` while the time of the sign has not gone by, and is the word that copies again when it has.
fn pressed_says_copied_for_a_moment(cx: &mut TestAppContext, room: &Room, name: &'static str) {
    let word = |cx: &mut TestAppContext| cx.update(|cx| room.states.read(cx).copy_word());
    let ordinary = tr!(words::COPY_DETAILS);
    assert_eq!(word(cx), ordinary, "before the press it is the word that copies");
    cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string())));
    click(cx, room.handle, name);
    let copied = cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text())).expect("the press copied something");
    assert_ne!(copied, "before", "the press copied");
    assert_ne!(word(cx), ordinary, "and the word is another one, which says that it did");
    // Its time goes by on the executor's clock and on the window's own: the word is the one that copies again.
    let time = widgets::Dur::CONFIRM;
    cx.executor().advance_clock(time);
    widgets::advance_clock(time);
    cx.run_until_parked();
    assert_eq!(word(cx), ordinary, "when its time is up the word goes back");
}

#[gpui_kit::test]
fn copy_details_on_the_card_of_a_start_that_failed_says_copied_for_a_moment(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let told = vec![
        Event::Reset,
        Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: Some("older-session".into()) },
        Event::Note { text: "no session: Resource not found".into(), bad: true },
        Event::Over,
    ];
    let room = room_of(cx, true, told);
    assert!(spots(cx, room.handle).contains_key("chat-state-copy-details"), "the card has the word");
    pressed_says_copied_for_a_moment(cx, &room, "chat-state-copy-details");
}

#[gpui_kit::test]
fn copy_details_on_the_band_of_an_ended_thread_says_copied_for_a_moment(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let told = vec![
        Event::Note { text: "the agent ended (exit code 3)".into(), bad: true },
        Event::Note { text: "boom: out of memory\nat run (agent.js:42:9)".into(), bad: false },
        Event::Over,
    ];
    let room = room(cx, true, "/w", told);
    click(cx, room.handle, "chat-ended-details");
    assert!(spots(cx, room.handle).contains_key("chat-ended-copy-details"), "open, the band has the word");
    pressed_says_copied_for_a_moment(cx, &room, "chat-ended-copy-details");
}
