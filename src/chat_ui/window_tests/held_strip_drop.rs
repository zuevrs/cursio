//! A line of the strip that is carried by hand and let go on another moves where the first words of the Thread stand as a row of the conversation and not in the strip (b2280): four
//! messages said before the agent is up, the first a row of the Thread and the three others in the strip, and the strip's third carried onto its first (`[one, four, two, three]`), the
//! first carried after the last, the last carried into the middle. What is tried is the kit's own drag with the button down, as `queue_drag` does for a strip that lists every line that
//! waits; the lines that wait for the agent are moved whole (`hold_move`).
//!
//! The clock of motion is pinned and the field is let settle first. In a Thread that begins the foot (the field, the chip and the card of the strip over it) is still gliding down under the
//! row of the first words for a moment after the first words are said, and a hand that goes to a place that was read before the foot moved is over another line when it gets there: the blue
//! line is lit by a frame and the line is let go on what stands there now, so that nothing moves. A test that does not wait for the foot, as the first form of this one did not, tried that and
//! not the drop (a run of it moved the foot by 87, 32 and 30 points in three frames).

use super::held_messages::{on_its_way, say};
use super::*;
use crate::chat::Input;
use gpui_kit::InputEvent as _;

fn at(x: f32, y: f32) -> gpui_kit::Point<gpui_kit::Pixels> {
    gpui_kit::point(px(x), px(y))
}

fn middle(boxes: &Boxes, name: &str) -> (f32, f32) {
    let found = boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", names_with(boxes, "chat-queue")));
    (found.0 + found.2 / 2.0, found.1 + found.3 / 2.0)
}

fn down(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position: at(x, y), modifiers: Default::default(), click_count: 1, first_mouse: false };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The pointer goes to the place, with the button down: what is drawn with it there.
fn glide(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        let event = gpui_kit::MouseMoveEvent { position: at(x, y), pressed_button: Some(gpui_kit::MouseButton::Left), modifiers: Default::default() };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
        window.render_frame(cx);
        boxes_drawn()
    })
    .expect("the window is open")
}

/// The button is let go where the pointer is.
fn release(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position: at(x, y), modifiers: Default::default(), click_count: 1 };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The line named `from` is taken in the middle, carried a little way and then to the middle of the line named `to`, and let go there; what was drawn with the pointer over `to`.
fn carry(cx: &mut TestAppContext, handle: AnyWindowHandle, boxes: &Boxes, from: &str, to: &str) -> Boxes {
    let (start, end) = (middle(boxes, from), middle(boxes, to));
    down(cx, handle, start);
    glide(cx, handle, (start.0 + 6.0, start.1 + 6.0));
    glide(cx, handle, (start.0 + 8.0, start.1 + 8.0));
    let over = glide(cx, handle, end);
    release(cx, handle, end);
    over
}

/// What the window told the engine to move: nothing, for the lines that wait for the agent are not the engine's yet.
fn moves_told() -> Vec<(usize, usize)> {
    said_so()
        .into_iter()
        .filter_map(|input| match input {
            Input::QueueMove { from, to, .. } => Some((from, to)),
            _ => None,
        })
        .collect()
}

/// The strip as it is drawn now, the card of its chip open, in a window of the width that is given or as the test window is.
fn strip_drawn(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, width: Option<f32>) -> Boxes {
    match width {
        Some(width) => drawn_with_card(window, cx, view, "chat-foot-chip-queue", width),
        None => frames_with_card(window, cx, view, "chat-foot-chip-queue"),
    }
}

/// A Thread whose agent is on its way up, and four messages said to it: the first stands as a row of the Thread, the other three in the strip. The strip as drawn once the foot has settled
/// under the row of the first words (a test pins the clock of motion first, `step_clock_in_test`, and the time that the foot takes is given here).
fn four_said(cx: &mut TestAppContext, width: Option<f32>) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>, Boxes) {
    let (guard, handle, _terminal, view) = chat_window(cx, true, on_its_way());
    forget_told();
    let boxes = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            for words in ["one", "two", "three", "four"] {
                say(&view, words, window, cx);
            }
            assert_eq!(view.read(cx).held_words(), ["one", "two", "three", "four"], "all four are held, in the order they were said");
            for _ in 0..4 {
                window.render_frame(cx);
                crate::widgets::advance_clock(std::time::Duration::from_millis(400));
            }
            let boxes = strip_drawn(window, cx, &view, width);
            // At rest: a frame a moment later draws the strip where it was read, or a hand that goes to a line goes to what is there when it gets there.
            crate::widgets::advance_clock(std::time::Duration::from_millis(400));
            let later = strip_drawn(window, cx, &view, width);
            assert_eq!(later.get("chat-queued-row-0"), boxes.get("chat-queued-row-0"), "the strip stands where it was read: {:?}", names_with(&boxes, "chat-queue"));
            later
        })
        .unwrap();
    (guard, handle, view, boxes)
}

#[gpui_kit::test]
fn a_line_of_the_strip_let_go_on_another_moves_where_the_first_words_stand_as_a_row_of_the_thread(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view, boxes) = four_said(cx, None);
    for n in 0..3 {
        assert!(boxes.contains_key(format!("chat-queued-row-{n}").as_str()), "the strip has a row for each of the three that wait: {:?}", names_with(&boxes, "chat-queue"));
    }
    assert!(!boxes.contains_key("chat-queued-row-3"), "and none for the first, which stands as a row of the Thread: {:?}", names_with(&boxes, "chat-queue"));
    // The strip's third goes before its first: from below, so it lands over the first's top edge.
    let over = carry(cx, handle, &boxes, "chat-queued-row-2", "chat-queued-row-0");
    assert!(over.contains_key("chat-queue-landing"), "the blue line shows where it lands: {:?}", names_with(&over, "chat-queue"));
    assert_eq!(cx.update(|cx| view.read(cx).held_words()), ["one", "four", "two", "three"], "the line took the first place of the strip and the lines between shifted by one");
    assert!(moves_told().is_empty(), "the engine was told nothing: the lines that wait for the agent are not its own yet: {:?}", moves_told());
}

#[gpui_kit::test]
fn the_lines_of_the_strip_are_carried_down_and_up_among_themselves_beside_the_row_of_the_first_words(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view, boxes) = four_said(cx, Some(900.0));
    // The strip's first goes after its last: from above, so it lands under the last's lower edge.
    carry(cx, handle, &boxes, "chat-queued-row-0", "chat-queued-row-2");
    assert_eq!(cx.update(|cx| view.read(cx).held_words()), ["one", "three", "four", "two"], "the line went to the last place of the strip: the first words stay the first of all");
    // The strip as it is drawn now: its last goes to its middle.
    let after = cx.update_window(handle, |_, window, cx| drawn_with_card(window, cx, &view, "chat-foot-chip-queue", 900.0)).unwrap();
    carry(cx, handle, &after, "chat-queued-row-2", "chat-queued-row-1");
    assert_eq!(cx.update(|cx| view.read(cx).held_words()), ["one", "three", "two", "four"], "and the last of the strip went before the one that was in the middle");
}
