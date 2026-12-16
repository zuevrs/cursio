//! The strip of a Thread with more messages than it has ticks (`history_rail/window.rs`), in a real window of GPUI's test context: the ticks are a window of consecutive messages that
//! goes along them by the wheel, by the keys and by what is read, and that stands still under a pointer that rests on the strip. The input is the window's own (`dispatch_event`).

use super::jump_glide::let_the_jump_end;
use super::*;
use crate::chat_ui::history_rail::frame_height;
use std::collections::BTreeMap;

type Boxes = BTreeMap<String, (f32, f32, f32, f32)>;

/// Where the pointer is parked to be off the strip and off its card.
const AWAY: f32 = 1000.0;

/// `count` turns as the window hears them: a message of the person (its text is `message N`), an answer and the end of the turn. His messages are the items 0, 3, 6 and so on.
fn turns(count: usize) -> Vec<Event> {
    let mut said = Vec::new();
    for n in 0..count {
        said.push(Event::User { text: format!("message {n}"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Answer {n}: what was found in the files, in a few words."), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..4 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
    }
}

fn size_to(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32, height: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(height)));
        window.bounds_changed(cx);
    })
    .unwrap();
    settle(cx, handle);
}

fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| frames_of(window, cx)).unwrap()
}

/// The numbers of the messages that have a tick, in order.
fn ticks_of(boxes: &Boxes) -> Vec<usize> {
    let mut found: Vec<usize> = boxes.keys().filter_map(|name| name.strip_prefix("history-tick-")?.parse().ok()).collect();
    found.sort_unstable();
    found
}

fn move_to(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    let event = gpui_kit::MouseMoveEvent { position: gpui_kit::point(px(x), px(y)), pressed_button: None, modifiers: gpui_kit::Modifiers::none() };
    window.dispatch_event(gpui_kit::PlatformInput::MouseMove(event), cx);
}

fn press_at(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    move_to(window, cx, x, y);
    let position = gpui_kit::point(px(x), px(y));
    let down = gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false };
    window.dispatch_event(gpui_kit::PlatformInput::MouseDown(down), cx);
    let up = gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 };
    window.dispatch_event(gpui_kit::PlatformInput::MouseUp(up), cx);
}

/// A turn of the wheel at a point: `up` points towards the earlier messages (the sign of a trackpad that is swiped down).
fn wheel_at(window: &mut Window, cx: &mut App, x: f32, y: f32, up: f32) {
    let wheel = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
        position: gpui_kit::point(px(x), px(y)),
        delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(up))),
        modifiers: gpui_kit::Modifiers::none(),
        touch_phase: gpui_kit::TouchPhase::Moved,
        source: gpui_kit::ScrollSource::Pointer,
    });
    window.dispatch_event(wheel, cx);
}

/// A turn of a wheel that counts in lines, at a point: `lines` of them, which is more than nothing for a turn that takes the rows down (towards the earlier messages), as a wheel of Windows says it.
fn lines_at(window: &mut Window, cx: &mut App, x: f32, y: f32, lines: f32) {
    let wheel = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
        position: gpui_kit::point(px(x), px(y)),
        delta: gpui_kit::ScrollDelta::Lines(gpui_kit::point(0.0, lines)),
        modifiers: gpui_kit::Modifiers::none(),
        touch_phase: gpui_kit::TouchPhase::Moved,
        source: gpui_kit::ScrollSource::Pointer,
    });
    window.dispatch_event(wheel, cx);
}

/// A key by the window's own input path, and the frames that follow it.
fn key(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| window.press(keys, cx)).unwrap();
    cx.run_until_parked();
    settle(cx, handle);
}

fn point_on_the_strip(cx: &mut TestAppContext, handle: AnyWindowHandle) -> (f32, f32) {
    let frame = boxes(cx, handle)["history-rail"];
    let at = (frame.0 + frame.2 / 2.0, frame.1 + frame.3 / 2.0);
    cx.update_window(handle, |_, window, cx| move_to(window, cx, at.0, at.1)).unwrap();
    settle(cx, handle);
    at
}

/// Where the row of the item `ix` begins, in points under the top of the list; none where it was not drawn.
fn row_under_top(view: &Entity<ChatView>, ix: usize, cx: &App) -> Option<f32> {
    let spans = view.read(cx).spans.borrow();
    spans.span_of(ix).map(|(top, _)| top - spans.top())
}

#[gpui_kit::test]
fn the_wheel_on_the_strip_goes_along_the_messages_and_the_thread_stays_where_it_is(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, turns(500));
    size_to(cx, handle, 1280.0, 900.0);
    let rest = boxes(cx, handle);
    assert_eq!(ticks_of(&rest), (469..500).collect::<Vec<_>>(), "the last 31 messages while the Thread is at its end");
    // His message 499 is the item 1497.
    let last_row = cx.update_window(handle, |_, _, cx| row_under_top(&view, 1497, cx)).unwrap();
    assert!(last_row.is_some(), "the last message is drawn");
    let (x, y) = point_on_the_strip(cx, handle);
    // 100 points of a swipe towards the first message are ten ticks.
    cx.update_window(handle, |_, window, cx| wheel_at(window, cx, x, y, 100.0)).unwrap();
    settle(cx, handle);
    let wheeled = boxes(cx, handle);
    assert_eq!(ticks_of(&wheeled), (459..490).collect::<Vec<_>>(), "the window went ten messages back, a tick for each");
    assert_eq!(frame_height(31), wheeled["history-rail"].3, "and is as tall as it was");
    assert_eq!(cx.update_window(handle, |_, _, cx| row_under_top(&view, 1497, cx)).unwrap(), last_row, "the Thread did not move");
    assert!(wheeled.contains_key("history-card"), "the pointer rests on the strip: the card is up, for the message that is under it now");
    // As far as the first message and no farther.
    for _ in 0..8 {
        cx.update_window(handle, |_, window, cx| wheel_at(window, cx, x, y, 10_000.0)).unwrap();
    }
    settle(cx, handle);
    assert_eq!(ticks_of(&boxes(cx, handle)), (0..31).collect::<Vec<_>>(), "the window stops at the first message");
    // And the other way, to the last.
    for _ in 0..8 {
        cx.update_window(handle, |_, window, cx| wheel_at(window, cx, x, y, -10_000.0)).unwrap();
    }
    settle(cx, handle);
    assert_eq!(ticks_of(&boxes(cx, handle)), (469..500).collect::<Vec<_>>(), "and at the last");
}

/// A notch of a wheel that the system is set to turn one screen at a time says four billion lines (`wheel::screens`): the window of the strip goes the ticks that it shows (31) and not to the first message
/// in one turn, and what the turn leaves over is nothing, so that the next small turn is the tick that it says.
#[gpui_kit::test]
fn a_notch_of_a_wheel_set_to_a_screen_at_a_time_moves_the_window_by_the_ticks_it_shows_and_carries_nothing_over(cx: &mut TestAppContext) {
    const SCREEN: f32 = u32::MAX as f32;
    let (_guard, handle, _terminal, view) = chat_window(cx, true, turns(500));
    size_to(cx, handle, 1280.0, 900.0);
    assert_eq!(ticks_of(&boxes(cx, handle)), (469..500).collect::<Vec<_>>(), "the last 31 messages while the Thread is at its end");
    let last_row = cx.update_window(handle, |_, _, cx| row_under_top(&view, 1497, cx)).unwrap();
    let (x, y) = point_on_the_strip(cx, handle);
    // A notch that takes the rows down (more than nothing) goes towards the earlier messages: back by the 31 ticks that the strip shows.
    cx.update_window(handle, |_, window, cx| lines_at(window, cx, x, y, SCREEN)).unwrap();
    settle(cx, handle);
    let wheeled = boxes(cx, handle);
    assert_eq!(ticks_of(&wheeled), (438..469).collect::<Vec<_>>(), "the window went back by the ticks that it shows");
    assert_eq!(frame_height(31), wheeled["history-rail"].3, "and is as tall as it was");
    assert_eq!(cx.update_window(handle, |_, _, cx| row_under_top(&view, 1497, cx)).unwrap(), last_row, "the Thread did not move");
    // Nothing was left over from the turn: ten points of a trackpad are the one tick that they say.
    cx.update_window(handle, |_, window, cx| wheel_at(window, cx, x, y, 10.0)).unwrap();
    settle(cx, handle);
    assert_eq!(ticks_of(&boxes(cx, handle)), (437..468).collect::<Vec<_>>(), "ten points are one tick, and no carry of the turn before is added to them");
    // Two notches the other way take it on to the last message, and no farther.
    for _ in 0..2 {
        cx.update_window(handle, |_, window, cx| lines_at(window, cx, x, y, -SCREEN)).unwrap();
    }
    settle(cx, handle);
    assert_eq!(ticks_of(&boxes(cx, handle)), (469..500).collect::<Vec<_>>(), "the window stops at the last message");
    // A wheel that spun free for more screens than a Thread has messages goes as far as the first message and no farther, and a notch of lines after it is the lines.
    cx.update_window(handle, |_, window, cx| lines_at(window, cx, x, y, 100.0 * SCREEN)).unwrap();
    settle(cx, handle);
    assert_eq!(ticks_of(&boxes(cx, handle)), (0..31).collect::<Vec<_>>(), "the window stops at the first message");
    let line = cx.update_window(handle, |_, window, _| f32::from(window.line_height())).unwrap();
    let ticks = (3.0 * line / 10.0).trunc() as usize;
    cx.update_window(handle, |_, window, cx| lines_at(window, cx, x, y, -3.0)).unwrap();
    settle(cx, handle);
    assert_eq!(ticks_of(&boxes(cx, handle)), (ticks..ticks + 31).collect::<Vec<_>>(), "a notch of three lines of {line} points, ten points to a tick, is the {ticks} ticks that it was");
}

/// What the notch did before the page, through the same window with `screens` held back (`wheel::Before`): four billion lines of the window are all of the ticks that there are, and the one notch takes the window of
/// the strip to the first message of five hundred. This is the fault that the page mends.
#[gpui_kit::test]
fn counted_in_lines_a_notch_of_such_a_wheel_took_the_window_of_the_strip_to_the_first_message(cx: &mut TestAppContext) {
    const SCREEN: f32 = u32::MAX as f32;
    let _before = crate::wheel::Before::held();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(500));
    size_to(cx, handle, 1280.0, 900.0);
    assert_eq!(ticks_of(&boxes(cx, handle)), (469..500).collect::<Vec<_>>(), "the last 31 messages while the Thread is at its end");
    let (x, y) = point_on_the_strip(cx, handle);
    cx.update_window(handle, |_, window, cx| lines_at(window, cx, x, y, SCREEN)).unwrap();
    settle(cx, handle);
    assert_eq!(ticks_of(&boxes(cx, handle)), (0..31).collect::<Vec<_>>(), "the one notch took the window to the first message, and not by the 31 ticks that it shows");
}

#[gpui_kit::test]
fn a_press_on_a_tick_of_a_long_thread_goes_there_and_moves_no_tick_while_the_pointer_rests(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, turns(500));
    size_to(cx, handle, 1280.0, 900.0);
    // The tick of the message 472, the fourth from the first that is drawn: within the way ahead of the end of the window, where a window that follows what is read would go on.
    let tick = boxes(cx, handle)["history-tick-472"];
    cx.update_window(handle, |_, window, cx| press_at(window, cx, tick.0 + 2.0, tick.1 + tick.3 / 2.0)).unwrap();
    let_the_jump_end(cx, handle);
    let pressed = boxes(cx, handle);
    assert_eq!(ticks_of(&pressed), (469..500).collect::<Vec<_>>(), "the pointer rests on the strip: no tick moved under it");
    assert_eq!(pressed["history-rail-active"], pressed["history-tick-472"], "the message that was pressed is the one that is read");
    // His message 472 is the item 1416.
    let at = cx.update_window(handle, |_, _, cx| row_under_top(&view, 1416, cx)).unwrap();
    assert!(at.is_some_and(|top| (top - S4).abs() <= 2.0), "the Thread went to it: {at:?}");
    // The pointer leaves: the window goes after what is read again, so that the message keeps six ticks of the way ahead above it (it had three).
    cx.update_window(handle, |_, window, cx| move_to(window, cx, AWAY, 300.0)).unwrap();
    settle(cx, handle);
    let after = ticks_of(&boxes(cx, handle));
    assert_eq!(after.len(), 31);
    assert!(after.contains(&472), "the message that is read is a tick: {after:?}");
    assert!(after[0] >= 466 && after[0] <= 469, "and the window went on by the ticks that its way ahead is short of, no more: {after:?}");
}

#[gpui_kit::test]
fn the_keys_reach_every_message_of_a_long_thread_and_the_window_goes_with_them(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, turns(200));
    size_to(cx, handle, 1280.0, 900.0);
    cx.update_window(handle, |_, window, cx| move_to(window, cx, AWAY, 300.0)).unwrap();
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
    })
    .unwrap();
    settle(cx, handle);
    key(cx, handle, "shift-tab");
    assert_eq!(cx.update_window(handle, |_, window, _| crate::controls::stop_here(window)).unwrap().as_deref(), Some("history-rail"), "the keyboard is on the strip");
    assert_eq!(ticks_of(&boxes(cx, handle)), (169..200).collect::<Vec<_>>(), "the last 31 of the 200 at first");
    key(cx, handle, "home");
    let first = boxes(cx, handle);
    assert_eq!(ticks_of(&first), (0..31).collect::<Vec<_>>(), "Home is the first message, and the window is taken there");
    assert_eq!(first["history-tick-lit"], first["history-tick-0"]);
    // A page is the ticks that the strip shows: from the first, to the message 31, which is past the end of the window by one, so the window goes on by what the way ahead is short of.
    key(cx, handle, "pagedown");
    let paged = boxes(cx, handle);
    assert_eq!(paged["history-tick-lit"], paged["history-tick-31"], "PageDown goes 31 messages on");
    assert_eq!(ticks_of(&paged), (7..38).collect::<Vec<_>>(), "and the window is where it keeps six ticks of the way ahead below the message");
    key(cx, handle, "end");
    let last = boxes(cx, handle);
    assert_eq!(ticks_of(&last), (169..200).collect::<Vec<_>>(), "End is the last message");
    assert_eq!(last["history-tick-lit"], last["history-tick-199"]);
}
