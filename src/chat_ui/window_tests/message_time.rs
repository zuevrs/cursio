//! The time of a message over its top edge while the pointer rests on it (`t1` of `build98_g2_threads_small_hands`): it comes 300 ms after the
//! pointer stopped (at once where no motion is wanted), stands in the room over the message at its right edge for what the user said and at its
//! left for what the agent said, goes when the pointer leaves, and is never there for a message that this window did not see come. The words and
//! the day of the time are in `when/tests.rs`. No agent runs: the Thread is told by hand, and the time is the window's motion clock, pinned and
//! moved by the test.

use super::composer_and_bar::frames_of;
use super::effort_card::without_motion;
use super::*;
use crate::chat::Event;
use std::collections::BTreeMap;
use std::time::Duration;

pub(super) type Boxes = BTreeMap<String, (f32, f32, f32, f32)>;

pub(super) fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..3 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
    }
}

pub(super) fn size_to(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32, height: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(height)));
        window.bounds_changed(cx);
    })
    .unwrap();
    settle(cx, handle);
}

pub(super) fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| frames_of(window, cx)).unwrap()
}

/// The pointer moves to a place of the window: one move, as a hand makes it.
pub(super) fn move_to(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32) {
    cx.update_window(handle, |_, window, cx| {
        let event = gpui_kit::MouseMoveEvent { position: gpui_kit::point(px(x), px(y)), pressed_button: None, modifiers: gpui_kit::Modifiers::none() };
        window.dispatch_event(gpui_kit::PlatformInput::MouseMove(event), cx);
    })
    .unwrap();
    settle(cx, handle);
}

/// Time goes by on the window's motion clock, and the Thread is drawn again at it.
pub(super) fn pass(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, ms: u64) {
    crate::widgets::advance_clock(Duration::from_millis(ms));
    cx.update(|cx| view.update(cx, |_, cx| cx.notify()));
    settle(cx, handle);
}

pub(super) fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

pub(super) fn said(text: &str) -> Event {
    Event::Said { text: text.into(), fresh: true }
}

/// What the agent tells the Thread now, after the first moments of its view.
pub(super) fn tell(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, told: Vec<Event>) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
    settle(cx, handle);
}

pub(super) fn at(found: &Boxes, name: &str) -> (f32, f32, f32, f32) {
    found.get(name).copied().unwrap_or_else(|| panic!("{name} is not drawn: {:?}", found.keys().collect::<Vec<_>>()))
}

pub(super) fn middle(one: (f32, f32, f32, f32)) -> (f32, f32) {
    (one.0 + one.2 / 2.0, one.1 + one.3 / 2.0)
}

/// A Thread whose view is past its first moments, in which the user said a thing and the agent answered it.
fn live_thread(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    live_thread_saying(cx, "It is fixed, and the tests pass.")
}

/// The same Thread, in which the agent's answer is `answer`.
pub(super) fn live_thread_saying(cx: &mut TestAppContext, answer: &str) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    size_to(cx, handle, 860.0, 760.0);
    pass(cx, handle, &view, 2_000);
    tell(cx, handle, &terminal, &view, vec![user("fix the build"), said(answer)]);
    // The rows that came a moment ago rise into their places (`motion::arrive`): the pictures of the Thread are of what stands still.
    pass(cx, handle, &view, 1_000);
    (guard, handle, terminal, view)
}

fn shown_time(cx: &mut TestAppContext, view: &Entity<ChatView>, ix: usize) -> String {
    cx.update(|cx| {
        let log = view.read(cx).terminal.read(cx).chat().expect("a conversation").items.clone();
        let stamp = view.read(cx).when_of(ix, &log).expect("the message has a time");
        super::super::when::time_words(stamp, super::super::when::wall(), &crate::sessions::utc_offset)
    })
}

#[gpui_kit::test]
fn the_time_comes_when_the_pointer_has_rested_300_ms_on_a_message_and_goes_when_it_leaves(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = live_thread(cx);
    let found = boxes(cx, handle);
    assert!(!found.contains_key("chat-time-0") && !found.contains_key("chat-time-1"), "no time while nobody points: {:?}", found.keys().collect::<Vec<_>>());
    let card = at(&found, "msg-box-0");
    let (x, y) = middle(card);
    move_to(cx, handle, x, y);
    pass(cx, handle, &view, 299);
    assert!(!boxes(cx, handle).contains_key("chat-time-0"), "299 ms is not a rest");
    pass(cx, handle, &view, 1);
    let found = boxes(cx, handle);
    let label = at(&found, "chat-time-0");
    // It stands in the room over the message, its words ending where the card ends (what the user said stands at the right edge).
    assert!(label.1 + label.3 <= card.1 + 0.5, "the label is over the card, not on it: {label:?} over {card:?}");
    assert!(label.1 >= card.1 - 2.0 * crate::chat_ui::when::LABEL_H, "and near it: {label:?} over {card:?}");
    assert!(((label.0 + label.2) - (card.0 + card.2)).abs() <= 1.5, "at its right edge: {label:?} for {card:?}");
    assert!(!found.contains_key("chat-time-1"), "only the message that the pointer is on");
    // The pointer leaves: it goes a moment after, so that a pointer on its way to the next block of a long answer does not make it blink.
    move_to(cx, handle, 4.0, 4.0);
    pass(cx, handle, &view, 60);
    assert!(boxes(cx, handle).contains_key("chat-time-0"), "60 ms after the pointer left it is still there");
    pass(cx, handle, &view, 40);
    assert!(!boxes(cx, handle).contains_key("chat-time-0"), "and 100 ms after it has gone");
}

#[gpui_kit::test]
fn what_the_agent_said_has_its_time_at_its_left_edge_over_its_first_line(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = live_thread(cx);
    let found = boxes(cx, handle);
    let answer = at(&found, "chat-said-1");
    let (x, y) = middle(answer);
    move_to(cx, handle, x, y);
    pass(cx, handle, &view, 300);
    let found = boxes(cx, handle);
    let label = at(&found, "chat-time-1");
    assert!(label.1 + label.3 <= answer.1 + 0.5, "over the answer: {label:?} over {answer:?}");
    assert!((label.0 - answer.0).abs() <= 1.5, "at its left edge: {label:?} for {answer:?}");
}

#[gpui_kit::test]
fn the_label_says_the_time_that_the_message_came_at_and_nothing_else_of_the_message_changes(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = live_thread(cx);
    let before = boxes(cx, handle);
    let (x, y) = middle(at(&before, "msg-box-0"));
    move_to(cx, handle, x, y);
    pass(cx, handle, &view, 300);
    let words = shown_time(cx, &view, 0);
    assert_eq!(words.len(), 5, "a time of today: {words}");
    assert!(words.chars().enumerate().all(|(place, letter)| if place == 2 { letter == ':' } else { letter.is_ascii_digit() }), "{words}");
    // No box of the conversation moved or changed its size while the label came and went: it is a thing of the room over the message.
    let after = boxes(cx, handle);
    for name in ["msg-box-0", "chat-said-1"] {
        assert_eq!(at(&before, name), at(&after, name), "{name} stays where it was");
    }
    // What is copied of a message is its words.
    cx.update(|cx| {
        let log = view.read(cx).terminal.read(cx).chat().expect("a conversation");
        assert_eq!(crate::chat_msgs::copy_text(&log.items[0]).as_deref(), Some("fix the build"));
        assert_eq!(crate::chat_msgs::copy_text(&log.items[1]).as_deref(), Some("It is fixed, and the tests pass."));
    });
}

#[gpui_kit::test]
fn a_pointer_that_keeps_moving_on_a_message_waits_300_ms_from_its_last_move(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = live_thread(cx);
    let card = at(&boxes(cx, handle), "msg-box-0");
    let (x, y) = middle(card);
    move_to(cx, handle, x, y);
    pass(cx, handle, &view, 250);
    move_to(cx, handle, x - 9.0, y);
    pass(cx, handle, &view, 250);
    assert!(!boxes(cx, handle).contains_key("chat-time-0"), "500 ms after it came but 250 after it last moved");
    pass(cx, handle, &view, 60);
    assert!(boxes(cx, handle).contains_key("chat-time-0"), "310 ms after its last move");
    // A move on a message whose time shows leaves it showing.
    move_to(cx, handle, x - 20.0, y);
    assert!(boxes(cx, handle).contains_key("chat-time-0"));
}

#[gpui_kit::test]
fn where_no_motion_is_wanted_the_time_shows_as_soon_as_the_pointer_is_on_the_message(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = live_thread(cx);
    let (x, y) = middle(at(&boxes(cx, handle), "msg-box-0"));
    without_motion(cx, |cx| {
        move_to(cx, handle, x, y);
        assert!(boxes(cx, handle).contains_key("chat-time-0"), "no wait where the system asked for less motion");
        move_to(cx, handle, 4.0, 4.0);
        assert!(!boxes(cx, handle).contains_key("chat-time-0"));
    });
    let _ = view;
}

#[gpui_kit::test]
fn a_message_that_was_in_the_thread_before_the_window_looked_has_no_time_however_long_the_pointer_rests(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![user("an old question"), said("an old answer")]);
    size_to(cx, handle, 860.0, 760.0);
    pass(cx, handle, &view, 2_000);
    let found = boxes(cx, handle);
    for (name, ix) in [("msg-box-0", 0), ("chat-said-1", 1)] {
        let (x, y) = middle(at(&found, name));
        move_to(cx, handle, x, y);
        pass(cx, handle, &view, 5_000);
        assert!(!boxes(cx, handle).contains_key(&format!("chat-time-{ix}")), "{name}: a time that was never seen is not made up");
    }
}

#[gpui_kit::test]
fn a_session_that_is_told_again_in_the_first_moments_of_a_window_has_no_times_and_what_comes_after_it_has(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    size_to(cx, handle, 860.0, 760.0);
    // The agent says the conversation again, as it does to a window that came late: all at once, in the first moments.
    tell(cx, handle, &terminal, &view, vec![user("one"), said("two"), user("three"), said("four")]);
    pass(cx, handle, &view, 5_000);
    tell(cx, handle, &terminal, &view, vec![user("a new one"), said("and its answer")]);
    let found = boxes(cx, handle);
    for (name, ix, shown) in [("msg-box-0", 0, false), ("chat-said-1", 1, false), ("msg-box-2", 2, false), ("chat-said-3", 3, false), ("msg-box-4", 4, true), ("chat-said-5", 5, true)] {
        let (x, y) = middle(at(&found, name));
        move_to(cx, handle, x, y);
        pass(cx, handle, &view, 300);
        assert_eq!(boxes(cx, handle).contains_key(&format!("chat-time-{ix}")), shown, "{name}");
    }
}

/// An answer of fourteen paragraphs: the list holds it as a row for each of its blocks.
fn long_answer() -> String {
    (1..=14).map(|n| format!("Paragraph {n} of the long answer: its words are there so that the answer is cut into rows of the list.")).collect::<Vec<_>>().join("\n\n")
}

#[gpui_kit::test]
fn a_long_answer_that_the_list_holds_as_rows_has_one_time_over_its_first_block_and_holds_it_from_block_to_block(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    // Tall enough for the whole answer to stand in view: a Thread follows its end, and the list draws only the rows that are in view.
    size_to(cx, handle, 860.0, 1_700.0);
    pass(cx, handle, &view, 2_000);
    tell(cx, handle, &terminal, &view, vec![user("write it all"), said(&long_answer())]);
    pass(cx, handle, &view, 1_000);
    let found = boxes(cx, handle);
    let first = at(&found, "chat-said-1");
    let (x, y) = middle(first);
    move_to(cx, handle, x, y);
    pass(cx, handle, &view, 300);
    let found = boxes(cx, handle);
    let label = at(&found, "chat-time-1");
    assert!(label.1 + label.3 <= first.1 + 0.5 && (label.0 - first.0).abs() <= 1.5, "over the first block, at its left edge: {label:?} over {first:?}");
    // The pointer goes on to the next block (its own row): the time stays, and stays one.
    move_to(cx, handle, x, first.1 + first.3 + 30.0);
    pass(cx, handle, &view, 200);
    let found = boxes(cx, handle);
    assert_eq!(found.keys().filter(|name| name.starts_with("chat-time-")).count(), 1, "one time for the message: {:?}", found.keys().collect::<Vec<_>>());
    assert_eq!(at(&found, "chat-time-1"), label, "and where it was, over the top edge of the message");
    // It goes when the pointer leaves the whole message.
    move_to(cx, handle, 4.0, 4.0);
    pass(cx, handle, &view, 100);
    assert!(!boxes(cx, handle).contains_key("chat-time-1"));
}

#[gpui_kit::test]
fn the_time_stays_when_the_pointer_goes_from_one_block_of_an_answer_to_the_next_whichever_of_the_two_is_told_first(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    size_to(cx, handle, 860.0, 1_700.0);
    pass(cx, handle, &view, 2_000);
    tell(cx, handle, &terminal, &view, vec![user("write it all"), said(&long_answer())]);
    pass(cx, handle, &view, 1_000);
    let (x, y) = middle(at(&boxes(cx, handle), "chat-said-1"));
    move_to(cx, handle, x, y);
    pass(cx, handle, &view, 300);
    let label = at(&boxes(cx, handle), "chat-time-1");
    // What a block says of the pointer, as the window tells it: the block `part` of the answer was come onto or left.
    let told = |cx: &mut TestAppContext, part: usize, over: bool| cx.update(|cx| view.update(cx, |this, cx| this.message_over(1, part, over, cx)));
    // The block that the pointer left is told first, and the next block a moment later: the label has not gone in between.
    told(cx, 0, false);
    pass(cx, handle, &view, 50);
    told(cx, 1, true);
    pass(cx, handle, &view, 200);
    assert_eq!(at(&boxes(cx, handle), "chat-time-1"), label, "left first, then the next block: the time stays where it was");
    // The block that the pointer came onto is told first, and that the block before it was left comes after, and is no news.
    told(cx, 2, true);
    told(cx, 1, false);
    pass(cx, handle, &view, 200);
    assert_eq!(at(&boxes(cx, handle), "chat-time-1"), label, "the next block first, then the one left: the time stays too");
    // The block that the pointer is on is the one that lets it go, and then the time goes.
    told(cx, 2, false);
    pass(cx, handle, &view, 100);
    assert!(!boxes(cx, handle).contains_key("chat-time-1"), "the pointer left the message");
}
