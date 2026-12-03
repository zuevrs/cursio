//! The strip in the margin of a Thread (his direction of 2026-12-02, b4725, on Cursor's rail), in a real window of GPUI's test context: where the margin beside the column holds it
//! (`history_rail::MARGIN_LEAST`) it stands in the margin with a frame that a thumb can find and the words stop short of it, never under it; where it does not it is not drawn, and
//! the column has the same two edges either way: the strip takes no room from the words. The rules by themselves are `tests/strip_narrow.rs`; the helpers of this file are shared with
//! `strip_left.rs` and the tests of the Thread's edges.

use super::jump_glide::let_the_jump_end;
use super::*;
use crate::chat_ui::history_rail::{AIR, FRAME, INSET, MARGIN_LEAST, room_beside};
use std::collections::BTreeMap;

/// One drawn box: x, y, width, height.
pub(super) type Square = (f32, f32, f32, f32);
pub(super) type Boxes = BTreeMap<String, Square>;

/// `count` turns as the window hears them: a message of the person (`message N`), an answer of `paragraphs` paragraphs, the end of the turn.
pub(super) fn turns(count: usize, paragraphs: usize) -> Vec<Event> {
    let mut said = Vec::new();
    for n in 0..count {
        said.push(Event::User { text: format!("message {n}"), queued: false, files: Vec::new() });
        let answer: Vec<String> = (0..paragraphs).map(|line| format!("Answer {n}, paragraph {line}: what was found in the files, in a few words.")).collect();
        said.push(Event::Said { text: answer.join("\n\n"), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

/// The window drawn until what the strip measures has settled, and the Thread has laid its rows out again for what it measured.
pub(super) fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..6 {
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

/// How many ticks the strip draws (`history-tick-lit` is a second name of one of them and is not counted).
pub(super) fn dashes_in(boxes: &Boxes) -> usize {
    boxes.keys().filter(|name| name.strip_prefix("history-tick-").is_some_and(|rest| rest.parse::<usize>().is_ok())).count()
}

/// The boxes of the words of the Thread that are in view: what the agent said and the cards of the person's own messages.
fn words_of(boxes: &Boxes) -> Vec<(&String, &Square)> {
    boxes.iter().filter(|(name, _)| name.starts_with("chat-said-") || name.starts_with("msg-box-")).collect()
}

/// Where the words end at the right, and begin at the left: the farthest of their boxes.
pub(super) fn extent(boxes: &Boxes) -> (f32, f32) {
    let words = words_of(boxes);
    assert!(!words.is_empty(), "some words are in view: {:?}", boxes.keys().collect::<Vec<_>>());
    let right = words.iter().map(|(_, b)| b.0 + b.2).fold(f32::MIN, f32::max);
    let left = words.iter().map(|(_, b)| b.0).fold(f32::MAX, f32::min);
    (left, right)
}

#[gpui_kit::test]
fn where_the_margin_holds_it_the_strip_stands_in_the_margin_and_the_words_stop_short_of_it_and_stand_where_they_stand_without_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(6, 5));
    for width in [COLUMN + 2.0 * MARGIN_LEAST, 900.0, 950.0, 1280.0, 1800.0] {
        size_to(cx, handle, width, 700.0);
        let drawn = boxes(cx, handle);
        assert!(drawn.contains_key("history-rail"), "at {width} the strip is there: {:?}", drawn.keys().filter(|name| name.starts_with("history")).collect::<Vec<_>>());
        assert_eq!(dashes_in(&drawn), 6, "at {width}: one tick for each message of his");
        let frame = drawn["history-rail"];
        assert_eq!(frame.2, FRAME, "at {width} the frame is {FRAME} points wide: {frame:?}");
        assert!(frame.2 >= crate::controls::HIT && frame.3 >= crate::controls::HIT, "at {width} a thumb finds {} points each way: {frame:?}", crate::controls::HIT);
        assert!((frame.0 - INSET).abs() <= 0.5, "at {width} it begins {INSET} points from the pane's left edge: {frame:?}");
        let (left, right) = extent(&drawn);
        assert!(left >= frame.0 + frame.2 + AIR - 0.5, "at {width} the words begin at {left} and the frame ends at {}: never over the words", frame.0 + frame.2);
        // The strip takes none of the room: the column is where the rules put it with no strip at all, in the middle of the pane, the same margin at both edges.
        assert!((left - room_beside(width)).abs() <= 0.5, "at {width} the words begin where the margin ends, {}: {left}", room_beside(width));
        assert!((width - right - left).abs() <= 0.5, "at {width} the same room is left at both edges: {left} to {right}");
    }
}

#[gpui_kit::test]
fn where_the_margin_is_under_the_least_there_is_no_strip_and_the_column_has_the_same_margin_at_both_edges(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(6, 5));
    // The last width is two under the least, not one: layout puts a box on a whole point, and a pane that leaves an odd number of points beside the column gives 52 to one edge and 51 to the other.
    for width in [380.0_f32, 420.0, 678.0, 766.0, 850.0, COLUMN + 2.0 * MARGIN_LEAST - 2.0] {
        size_to(cx, handle, width, 700.0);
        let drawn = boxes(cx, handle);
        assert!(!drawn.contains_key("history-rail") && dashes_in(&drawn) == 0, "at {width} there is no strip: {:?}", drawn.keys().filter(|name| name.starts_with("history")).collect::<Vec<_>>());
        let (left, right) = extent(&drawn);
        assert!((left - room_beside(width)).abs() <= 0.5, "at {width} the words begin at the margin of the column: {left}");
        assert!((width - right - left).abs() <= 0.5, "at {width} the same room is left at both edges: {left} to {right}");
    }
}

#[gpui_kit::test]
fn two_messages_have_a_strip_of_two_ticks_where_the_margin_holds_it(cx: &mut TestAppContext) {
    // Two messages whose answers do not fit one screen (a Thread that fits has no strip at any number of messages: `Hidden::Fits`).
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(2, 12));
    for width in [COLUMN + 2.0 * MARGIN_LEAST, 900.0, 1400.0] {
        size_to(cx, handle, width, 700.0);
        let drawn = boxes(cx, handle);
        assert_eq!(dashes_in(&drawn), 2, "at {width}: a tick for each of his two messages: {:?}", drawn.keys().filter(|name| name.starts_with("history")).collect::<Vec<_>>());
        let frame = drawn["history-rail"];
        assert_eq!(frame.2, FRAME, "at {width} the frame is {FRAME} points wide: {frame:?}");
        assert!(frame.2 >= crate::controls::HIT && frame.3 >= crate::controls::HIT, "at {width} a thumb finds {} points each way: {frame:?}", crate::controls::HIT);
        assert!((frame.0 - INSET).abs() <= 0.5, "at {width} it begins {INSET} points from the pane's left edge: {frame:?}");
        let (first, second) = (drawn["history-tick-0"], drawn["history-tick-1"]);
        assert!(second.1 > first.1 + first.3, "at {width} the ticks do not touch: {first:?} {second:?}");
        assert_eq!(drawn["history-rail-active"], second, "at {width} the second is read, as the Thread is at its end");
        // Mended for build167: the ticks are all 6 long at rest (Cursor's) and the one that is read is the plain text, not a longer one.
        assert_eq!(second.2, first.2, "at {width} the one that is read is as long as the other at rest: {first:?} {second:?}");
        let (left, _) = extent(&drawn);
        assert!(left >= frame.0 + frame.2 + AIR - 0.5, "at {width} the words begin at {left} and the frame ends at {}: never over the words", frame.0 + frame.2);
    }
}

#[gpui_kit::test]
fn every_tick_has_a_frame_of_at_least_the_hit_size_in_height_in_the_narrowest_pane_that_has_the_strip(cx: &mut TestAppContext) {
    // Two messages: the fewest that have a strip, and so the smallest frame (2 x 10 + 2 x 6 = 32 points: a press anywhere in it goes to the nearest tick).
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(2, 8));
    let narrowest = COLUMN + 2.0 * MARGIN_LEAST;
    size_to(cx, handle, narrowest, 700.0);
    let drawn = boxes(cx, handle);
    assert_eq!(dashes_in(&drawn), 2, "the strip is there at {narrowest}: {:?}", drawn.keys().filter(|name| name.starts_with("history")).collect::<Vec<_>>());
    let frame = drawn["history-rail"];
    assert!(frame.3 >= crate::controls::HIT, "the frame is {} points tall at the narrowest: {frame:?}", crate::controls::HIT);
    assert!((frame.3 - 32.0).abs() <= 0.5, "and it is the 32 points of two ticks: {frame:?}");
}

// Mended to the new fact (his A1083a, b4001, and his direction of 2026-12-02, b4725; rule 8): a message alone has no strip, and the second brings it into the margin with the words where
// they were: the column has the same two edges with or without the strip, so nothing moves at either message. The places that the words had at one message were pins of the look and are not
// asked: the test says only that they do not move.
#[gpui_kit::test]
fn the_second_message_brings_the_strip_into_the_margin_and_the_words_are_where_they_were(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, turns(1, 12));
    size_to(cx, handle, 1000.0, 700.0);
    let one = boxes(cx, handle);
    assert!(!one.contains_key("history-rail"), "a message alone is no strip");
    let (one_left, one_right) = extent(&one);
    // The second comes while the window is open: the strip comes, and the words are where they were.
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&turns(1, 12), cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
    settle(cx, handle);
    let two = boxes(cx, handle);
    assert_eq!(dashes_in(&two), 2, "two are the first that have the strip: {:?}", two.keys().filter(|name| name.starts_with("history")).collect::<Vec<_>>());
    let (left, right) = extent(&two);
    assert!((left - one_left).abs() <= 0.5 && (right - one_right).abs() <= 0.5, "and the words are where they were: {one_left} to {one_right} before, {left} to {right} after");
}

#[gpui_kit::test]
fn a_pane_that_is_made_narrower_takes_the_strip_away_and_when_it_is_wide_again_the_words_come_back(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(6, 5));
    size_to(cx, handle, 1280.0, 700.0);
    let wide = boxes(cx, handle);
    assert!(wide.contains_key("history-rail"), "wide: the strip is in the margin");
    let (_, wide_right) = extent(&wide);
    assert!((wide_right - (1280.0 + 780.0) / 2.0).abs() <= 0.5, "wide: the column is in the middle: {wide_right}");
    size_to(cx, handle, 678.0, 700.0);
    let narrow = boxes(cx, handle);
    assert!(!narrow.contains_key("history-rail"), "narrow: the margin cannot hold the strip");
    let (narrow_left, narrow_right) = extent(&narrow);
    assert!((narrow_left - room_beside(678.0)).abs() <= 0.5, "narrow: the words begin at the margin of the column: {narrow_left}");
    assert!((narrow_right - (678.0 - narrow_left)).abs() <= 0.5, "narrow: and end at the same margin at the right: {narrow_right}");
    size_to(cx, handle, 1280.0, 700.0);
    let again = boxes(cx, handle);
    let (_, again_right) = extent(&again);
    assert!(again.contains_key("history-rail"), "wide again: the strip is back");
    assert!((again_right - wide_right).abs() <= 0.5, "wide again: the words are where they were: {again_right}");
}

#[gpui_kit::test]
fn the_layout_is_the_same_at_the_next_frame_so_that_the_strip_does_not_come_and_go_at_the_least_that_holds_it(cx: &mut TestAppContext) {
    // Whether the strip is drawn is a thing of the width and of the messages, and not of how the Thread was laid out the frame before: drawn again and again, nothing moves.
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(4, 12));
    for width in [900.0_f32, COLUMN + 2.0 * MARGIN_LEAST, COLUMN + 2.0 * MARGIN_LEAST - 1.0, 678.0] {
        size_to(cx, handle, width, 700.0);
        let first = boxes(cx, handle);
        settle(cx, handle);
        settle(cx, handle);
        let later = boxes(cx, handle);
        assert_eq!(extent(&first), extent(&later), "at {width} the words are where they were");
        assert_eq!(first.contains_key("history-rail"), later.contains_key("history-rail"), "at {width} the strip does not come and go");
    }
}

#[gpui_kit::test]
fn a_press_on_a_tick_goes_to_its_message(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, turns(12, 6));
    size_to(cx, handle, 1000.0, 700.0);
    let drawn = boxes(cx, handle);
    assert_eq!(dashes_in(&drawn), 12);
    let dash = drawn["history-tick-4"];
    let (x, y) = (dash.0 + dash.2 / 2.0, dash.1 + dash.3 / 2.0);
    cx.update_window(handle, |_, window, cx| {
        let at = gpui_kit::point(px(x), px(y));
        window.dispatch_event(gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position: at, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }), cx);
        let down = gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position: at, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false };
        window.dispatch_event(gpui_kit::PlatformInput::MouseDown(down), cx);
        let up = gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position: at, modifiers: gpui_kit::Modifiers::none(), click_count: 1 };
        window.dispatch_event(gpui_kit::PlatformInput::MouseUp(up), cx);
    })
    .unwrap();
    // The jump that a press takes glides (`build309`, his A900c): the clock goes on until it is over, and the list is where the cut put it.
    let_the_jump_end(cx, handle);
    // His fifth message is the item 12 (a turn is three items here).
    let at = cx.update_window(handle, |_, _, cx| view.read(cx).spans.borrow().span_of(12).map(|(top, _)| top - view.read(cx).spans.borrow().top())).unwrap();
    let at = at.expect("his fifth message is drawn: the Thread went to it");
    assert!((at - S4).abs() <= 2.0, "it lands where a row lands under the top of the list, {S4} points: {at}");
}
