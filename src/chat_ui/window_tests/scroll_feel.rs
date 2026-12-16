//! What a wheel or a trackpad does over a Thread since gpui-kit 0.8 (build110, t2; mended in build197, k3 and in build308, F02). A kit 0.8 scroll area
//! stretches past its ends for a precise swipe on a Mac (a person feels that as a bounce) and owns the vertical wheel over everything in it; build110
//! wrote this file when the list of a Thread was the kit's own. It is Cursio's copy of the kit's scroller now (`scroller.rs`, `fix162_thread_scroll_jumps`),
//! which kit 0.8.1 does not make unnecessary (`scroll_proof.rs`) and which has the kit's bounce again since build308, a smaller one (`thread_rubber_band.rs`
//! pins its numbers), so what is pinned here is what a person feels now: the end of a Thread is drawn out a little by a swipe of a pad and comes back
//! (a line wheel stops plain), the first touch at the end moves the rows by the touch alone, and the box of an opened command (which scrolls its own
//! lines) must still be read at the end of the Thread while the Thread keeps the wheel wherever it can move (`nested_scroll`, which gives back what
//! kit 0.7.3's mask did).

use super::follow_and_line::{Boxes, began};
use super::follow_idle::{frames, moment};
use super::*;
use crate::chat::{Detail, Event, How};
use gpui_kit::{Modifiers, PlatformInput, ScrollDelta, ScrollEvent, ScrollSource, TouchPhase};

/// How many short turns come before the call. Mended to the test's own premise: six turns no longer make the Thread taller than its pane of 900 (the rows are shorter than they were, the first message
/// stands in sight with the Thread at its end), and a Thread that has nothing to scroll has no end to be drawn out past, so the turns are twelve.
const TURNS: usize = 12;

/// The call of `thread_ending_with_a_long_call`: each turn is three items (the person's words, the answer, the end), the person's words that ask for the call come after the turns and the call is the next item.
const CALL: usize = 3 * TURNS + 1;

/// The name of the last answer of the Thread, the one after the call.
fn last_answer() -> String {
    format!("chat-said-{}", CALL + 1)
}

/// Twelve short turns, so that the Thread is taller than its pane; then a command that printed `lines` lines, and its answer. At the end of such a
/// Thread the call, once it is opened, is in view.
fn thread_ending_with_a_long_call(lines: usize) -> Vec<Event> {
    let mut said = Vec::new();
    for n in 0..TURNS {
        said.push(Event::User { text: format!("message {n}"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Answer {n}: what was found in the files, in a few words."), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    // What a command printed is one detail for each of its lines.
    let details: Vec<Detail> = (1..=lines).map(|n| Detail::Output(format!("test line {n} ... ok"))).collect();
    said.push(Event::User { text: "run the tests".into(), queued: false, files: Vec::new() });
    said.push(began("t1", "cargo test", "execute"));
    said.push(Event::ToolEnded { id: "t1".into(), title: "cargo test".into(), ok: true, details, stopped: false });
    said.push(Event::Said { text: "The tests pass.".into(), fresh: true });
    said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    said
}

/// A packet of the wheel or a trackpad over a point of the window, in pixels (`dy` is negative towards the end of a Thread) and in the phase of a
/// gesture; a trackpad's gesture is a `Started`, some `Moved` and an `Ended`, and a plain wheel of a smooth-scrolling mouse is `Moved` alone.
fn packet(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32), dy: f32, phase: TouchPhase) {
    cx.update_window(handle, |_, window, cx| {
        let wheel = PlatformInput::Scroll(ScrollEvent {
            position: gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y)),
            delta: ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(dy))),
            modifiers: Modifiers::none(),
            touch_phase: phase,
            source: ScrollSource::Pointer,
        });
        window.dispatch_event(wheel, cx);
    })
    .unwrap();
}

/// A turn of the wheel of a mouse that counts in lines (`dy` lines, negative towards the end of a Thread).
fn notches(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32), dy: f32) {
    cx.update_window(handle, |_, window, cx| {
        let wheel = PlatformInput::Scroll(ScrollEvent {
            position: gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y)),
            delta: ScrollDelta::Lines(gpui_kit::point(0.0, dy)),
            modifiers: Modifiers::none(),
            touch_phase: TouchPhase::Moved,
            source: ScrollSource::Pointer,
        });
        window.dispatch_event(wheel, cx);
    })
    .unwrap();
}

/// A point over the box of a call that is in view and clear of what lies over the bottom of the Thread (the field and its pill): the middle of the
/// part of the box that is in the list.
fn over_the_box(call: (f32, f32, f32, f32), list: (f32, f32, f32, f32)) -> (f32, f32) {
    let (top, bottom) = (call.1.max(list.1), (call.1 + call.3).min(list.1 + list.3 - 100.0));
    (call.0 + call.2 / 2.0, (top + bottom) / 2.0)
}

/// A window tall enough for the box of a call, the words after it and the field.
const HEIGHT: f32 = 900.0;

fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Boxes {
    frames(cx, handle, view, HEIGHT)
}

/// The window with the Thread of `thread_ending_with_a_long_call`, its call opened and the Thread at its end.
fn call_opened(cx: &mut TestAppContext, lines: usize) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>, Boxes) {
    let (guard, handle, _terminal, view) = chat_window(cx, true, thread_ending_with_a_long_call(lines));
    super::effort_card_frames::bring_to_front(cx, handle);
    drawn(cx, handle, &view);
    view.update(cx, |view, cx| view.toggle(&format!("tool-{CALL}"), CALL, cx));
    assert!(cx.update(|cx| view.read(cx).is_open(&format!("tool-{CALL}"), false)), "the call is open");
    // MENDED to the new fact: a press on a row keeps that row where it is and lets go of the end, so the card grows below the call's head and the Thread
    // is no longer at its end (`press_tests.rs`). What these tests are about is a Thread that IS at its end with the call open, so the reader goes there.
    view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_end(cx)));
    // The Thread that follows its end takes the room of the opened card in a move: let it end.
    for _ in 0..10 {
        moment(cx, 100);
        drawn(cx, handle, &view);
    }
    let boxes = drawn(cx, handle, &view);
    (guard, handle, view, boxes)
}

fn box_offset(cx: &mut TestAppContext, view: &Entity<ChatView>) -> f32 {
    cx.update(|cx| f32::from(view.read(cx).nested.handle(CALL).offset().y))
}

fn is_scrolled_up(cx: &mut TestAppContext, view: &Entity<ChatView>) -> bool {
    cx.update(|cx| view.read(cx).list.read(cx).is_scrolled_up())
}

#[gpui_kit::test]
fn at_the_end_of_a_thread_the_wheel_over_an_opened_calls_box_scrolls_the_box_and_not_the_thread(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view, boxes) = call_opened(cx, 60);
    let call = boxes.get(&format!("chat-tool-out-{CALL}")).copied().unwrap_or_else(|| panic!("the box of the call is drawn: {:?}", boxes.keys().collect::<Vec<_>>()));
    assert!((120.0..=205.0).contains(&call.3), "the box is held to its most at rest: {call:?}");
    assert!(!is_scrolled_up(cx, &view), "the Thread is at its end");
    let (answer, list) = (boxes[&last_answer()], boxes["chat-transcript"]);
    assert!(answer.1 + answer.3 <= list.1 + list.3, "the end of the Thread is in view: {answer:?} in {list:?}");
    let spot = over_the_box(call, list);
    let most = cx.update(|cx| f32::from(view.read(cx).nested.handle(CALL).max_offset().y));
    assert!(most > 100.0, "the box has more lines than it shows: {most}");
    assert_eq!(box_offset(cx, &view), 0.0, "the box begins at its first line");
    packet(cx, handle, spot, -40.0, TouchPhase::Moved);
    assert_eq!(box_offset(cx, &view), -40.0, "a wheel that goes down moves the box: the Thread cannot move that way");
    let after = drawn(cx, handle, &view);
    assert!((after[&last_answer()].1 - answer.1).abs() < 0.5, "the Thread stays where it was: {:?} was {answer:?}", after[&last_answer()]);
    // To the end of the box, and no further.
    packet(cx, handle, spot, -4000.0, TouchPhase::Moved);
    assert_eq!(box_offset(cx, &view), -most, "the box stops at its last line");
    // A wheel that goes back up is the Thread's, which can move that way: as with kit 0.7.3's mask, the box is read going down at the end of the
    // Thread, and the Thread is what goes up.
    packet(cx, handle, spot, 30.0, TouchPhase::Moved);
    assert_eq!(box_offset(cx, &view), -most, "the box stays at its last line");
    drawn(cx, handle, &view);
    assert!(is_scrolled_up(cx, &view), "the Thread went up");
}

#[gpui_kit::test]
fn a_line_wheel_over_the_box_at_the_end_of_a_thread_reads_the_box_too(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view, boxes) = call_opened(cx, 60);
    let call = boxes[&format!("chat-tool-out-{CALL}")];
    notches(cx, handle, over_the_box(call, boxes["chat-transcript"]), -3.0);
    let offset = box_offset(cx, &view);
    assert!(offset < -20.0, "three notches of a mouse wheel move the box by lines, not by nothing: {offset}");
    assert!(!is_scrolled_up(cx, &view), "the Thread stays at its end");
}

#[gpui_kit::test]
fn away_from_the_end_of_a_thread_the_wheel_over_the_box_scrolls_the_thread_as_it_did_and_not_the_box(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view, boxes) = call_opened(cx, 60);
    let list = boxes["chat-transcript"];
    // The reader goes up a little, over the left edge of the list where no box stands: the Thread is no longer at its end, and the box has moved
    // down with the rows.
    packet(cx, handle, (list.0 + 6.0, list.1 + list.3 / 2.0), 120.0, TouchPhase::Moved);
    let up = drawn(cx, handle, &view);
    assert!(is_scrolled_up(cx, &view), "the reader is away from the end");
    let call = up[&format!("chat-tool-out-{CALL}")];
    assert!(call.1 > boxes[&format!("chat-tool-out-{CALL}")].1 + 100.0, "the box moved down with the rows: {call:?}");
    packet(cx, handle, over_the_box(call, list), -30.0, TouchPhase::Moved);
    let after = drawn(cx, handle, &view);
    assert_eq!(box_offset(cx, &view), 0.0, "the Thread can move that way, so it takes the wheel and the box stays at its first line");
    let moved = after[&format!("chat-tool-out-{CALL}")].1 - call.1;
    assert!((moved + 30.0).abs() < 1.0, "the rows moved by the wheel, towards the end: {moved}");
}

#[gpui_kit::test]
fn a_box_that_shows_all_of_its_lines_has_nothing_to_scroll_and_leaves_the_wheel_to_the_thread(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    // Three lines are shorter than the most that a box is held to: it is as tall as its lines and has nothing to scroll.
    let (_guard, handle, view, boxes) = call_opened(cx, 3);
    let call = boxes[&format!("chat-tool-out-{CALL}")];
    assert!(call.3 < 120.0, "three lines are a short box: {call:?}");
    packet(cx, handle, over_the_box(call, boxes["chat-transcript"]), -40.0, TouchPhase::Moved);
    assert_eq!(box_offset(cx, &view), 0.0, "a box that shows all of its lines has nothing to scroll");
}

/// How far the last answer of the Thread is from where it stands at rest, when a swipe has pulled the end of the list.
fn pulled(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, rest: f32) -> f32 {
    let boxes = drawn(cx, handle, view);
    let answer = boxes.get(&last_answer()).unwrap_or_else(|| panic!("the last answer is drawn: {:?}", boxes.keys().collect::<Vec<_>>()));
    answer.1 - rest
}

/// The frames that a Thread needs to come to rest after a touch: its moves of a tenth of a second and the return of a stretched edge.
fn settled(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Boxes {
    for _ in 0..16 {
        moment(cx, 100);
        drawn(cx, handle, view);
    }
    drawn(cx, handle, view)
}

/// Mended to the new fact (build308, F02). build110 pinned here that a trackpad swipe past the end of a Thread stretches it, by 1 to 36 points while the
/// finger holds it, and that the edge comes back when the finger lets go; build197 (k3) pinned that it does not, because the Thread's copy of the scroller
/// had no bounce (`fix162_thread_scroll_jumps` took the kit's out for the 40 points that the first touch from the exact end made the rows jump). It has one
/// again (`ScrollBounce` over `Padded`, `scroller.rs`; `thread_rubber_band.rs` pins its numbers and the first touch), so the same swipe draws the end out by a
/// few points, 24 at most, and they come back when the finger lets go. A line wheel still stops plain at the end. The control is the test after this one: a
/// swipe the other way from the end moves the rows by what it is, so the zeros that are left are an edge that came back and a wheel that does not stretch.
/// A list that is still the kit's own (the terminal-sessions view, `tsp_view.rs`) is not pinned here.
#[gpui_kit::test]
fn a_trackpad_swipe_past_the_end_of_a_thread_stretches_it_a_little_and_it_comes_back_and_a_turn_of_a_mouse_wheel_stops_plain(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view, boxes) = call_opened(cx, 3);
    let list = boxes["chat-transcript"];
    // Over the left edge of the list, where no box of a call stands.
    let spot = (list.0 + 6.0, list.1 + list.3 / 2.0);
    assert!(!is_scrolled_up(cx, &view), "the Thread is at its end");
    let rest = settled(cx, handle, &view)[&last_answer()].1;
    // The gestures of a finger: it touches, moves towards the end, which is where the Thread is already, and is still held there.
    packet(cx, handle, spot, 0.0, TouchPhase::Started);
    packet(cx, handle, spot, -60.0, TouchPhase::Moved);
    let held = pulled(cx, handle, &view, rest);
    eprintln!("build308 F02: the end of the Thread is pulled by {held} points while a finger holds it (build110 on the kit's own list: 1 to 36; build197 k3: 0)");
    assert!((-24.5..-1.0).contains(&held), "the end of the Thread is drawn out a few points while the finger holds it, 24 at most, the rows going up: {held}");
    assert!(!is_scrolled_up(cx, &view), "and the list did not move: the Thread follows its end still");
    // It lets go, and the edge comes back.
    packet(cx, handle, spot, 0.0, TouchPhase::Ended);
    settled(cx, handle, &view);
    let home = pulled(cx, handle, &view, rest);
    eprintln!("build308 F02: and {home} points of it are left a second and a half after the finger let go");
    assert!(home.abs() < 0.5, "the Thread is where it was: {home}");
    // A mouse wheel that counts in lines, turned past the end, does not stretch it.
    notches(cx, handle, spot, -5.0);
    let flat = pulled(cx, handle, &view, rest);
    assert!(flat.abs() < 0.5, "a line wheel stops at the end: {flat}");
}

/// What a person does first at the end of a Thread that follows its end: touches the trackpad to go up a little, then comes back with the wheel. The
/// list of a Thread has 16 points of padding above its rows and 24 below (`render.rs`); the kit's wheel (`gpui-base` `scroll_bounce.rs`) works out
/// where the end of a list is from `ListState::max_offset_for_scrollbar`, which leaves the padding out, while the list itself scrolls to the end
/// with it (`ListState::set_offset_from_scrollbar`). So on the kit's own list in 0.8.1 the first touch of the wheel at the end puts the list 40 points
/// short of its end, whatever the touch was (a mouse wheel and a finger alike), takes it off its end, and no turn of the wheel takes it to its end
/// again: the way back is the pill (build110, t2, measured that with the Thread on the kit's list, and kept this test ignored for the day that the
/// kit counts the padding). The Thread is not on the kit's list since `fix162_thread_scroll_jumps`: its list is Cursio's copy of the scroller
/// (`scroller.rs`), whose wheel handler counts the padding, as kit 0.7.3's list wheel did. Run on this tree (build197, k3) the test PASSES, so it is no longer
/// ignored and stands as a guard of the copy: a Thread that goes back to the kit's list turns it red (`scroll_proof.rs` says in numbers what the
/// kit's list does with its padding).
#[gpui_kit::test]
fn a_light_first_touch_at_the_end_of_a_thread_moves_the_rows_by_the_touch_alone_and_the_wheel_takes_the_reader_back_to_the_end(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view, boxes) = call_opened(cx, 3);
    let list = boxes["chat-transcript"];
    let spot = (list.0 + 6.0, list.1 + list.3 / 2.0);
    let rest = boxes[&last_answer()].1;
    assert!(!is_scrolled_up(cx, &view), "the Thread is at its end");
    // A finger that begins to go up: a few points at first. Mended to the new fact: a touch of up to four points leaves the Thread within reach of its end and, a quarter of a second
    // later, the Thread follows its end again by itself (`relatch_tests.rs`), so the first touch of this test is the smallest that stays: twelve points.
    packet(cx, handle, spot, 12.0, TouchPhase::Moved);
    let moved = settled(cx, handle, &view)[&last_answer()].1 - rest;
    // And the wheel back down, far more than there is to go.
    packet(cx, handle, spot, -400.0, TouchPhase::Moved);
    let back = settled(cx, handle, &view)[&last_answer()].1 - rest;
    let up = is_scrolled_up(cx, &view);
    eprintln!("build110 t2: a touch of 12 points moved the rows by {moved}; after the wheel back to the end they are {back} from where they were, and scrolled up is {up}");
    assert!((moved - 12.0).abs() < 1.5, "the touch moved the rows by what it is, 12 points: {moved}");
    assert!(back.abs() < 1.5 && !up, "the wheel took the reader back to the end, where the list follows: {back}, scrolled up {up}");
}

/// A notch of a wheel that the system turns one screen at a time says four billion lines (`wheel::screens`). Over the box of an opened call at the end of the Thread, where the box has the wheel (the Thread
/// cannot move that way), a notch reads the box by its height and does not take it to its last line, and the next goes on from there; a notch the other way is the Thread's, which can move that way, and the box
/// stays where it was read to.
#[gpui_kit::test]
fn at_the_end_of_a_thread_a_notch_of_a_wheel_set_to_a_screen_at_a_time_reads_the_box_by_its_height_and_the_other_way_is_the_threads(cx: &mut TestAppContext) {
    const SCREEN: f32 = u32::MAX as f32;
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view, boxes) = call_opened(cx, 120);
    let call = boxes[&format!("chat-tool-out-{CALL}")];
    let spot = over_the_box(call, boxes["chat-transcript"]);
    let (height, most) = cx.update(|cx| {
        let scrolled = view.read(cx).nested.handle(CALL);
        (f32::from(scrolled.bounds().size.height), f32::from(scrolled.max_offset().y))
    });
    assert!(height > 100.0 && most > 3.0 * height, "the box has more than three screens of its own to read: {most} for a height of {height}");
    // A notch towards the end of the Thread (a mouse says it with a minus): the Thread is at its end, so the box has it, by its height.
    notches(cx, handle, spot, -SCREEN);
    let one = box_offset(cx, &view);
    assert!((one + height).abs() < 0.5, "a notch is the height of the box, {height} points, and not its {most}: {one}");
    notches(cx, handle, spot, -SCREEN);
    let two = box_offset(cx, &view);
    assert!((two + 2.0 * height).abs() < 0.5, "and the next goes on from there: {two}");
    assert!(!is_scrolled_up(cx, &view), "the Thread stays at its end for what the box reads");
    // A notch the other way is the Thread's: the Thread goes up, a page of it, and the box stays where it is read to.
    notches(cx, handle, spot, SCREEN);
    settled(cx, handle, &view);
    assert!(is_scrolled_up(cx, &view), "the Thread went up");
    assert_eq!(box_offset(cx, &view), two, "and the box stayed where it was read to");
}
