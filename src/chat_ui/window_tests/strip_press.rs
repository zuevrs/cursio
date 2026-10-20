//! A press on the strip at the side of a Thread (`history_rail.rs`) for a message that is already in sight at the end of the Thread: the list
//! has nowhere to go, so the strip's mark moves to the message that was pressed, the row of that message flashes once where motion is wanted
//! (and the mark alone moves where it is not), and the mark follows the reader again as soon as he moves the Thread.

use super::*;
use crate::chat::{Event, How};
use crate::chat_ui::history_rail::FLASH;
use std::collections::BTreeMap;
use std::time::Duration;

type Boxes = BTreeMap<String, (f32, f32, f32, f32)>;

/// `count` turns as the window hears them: a message of the person (`message N`), a short answer and the end of the turn. His messages are the
/// items 0, 3, 6 and so on.
fn turns(count: usize) -> Vec<Event> {
    let mut said = Vec::new();
    for n in 0..count {
        said.push(Event::User { text: format!("message {n}"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Answer {n}: what was found in the files, in a few words."), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

/// The window drawn until what the strip measures has settled.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..4 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
    }
}

/// One frame and what it asks for: the time between a press and what is looked at after it is a frame and not four, for what lasts a moment.
fn one_frame(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
    cx.run_until_parked();
}

fn size_to(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32, height: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(height)));
        window.bounds_changed(cx);
    })
    .unwrap();
    settle(cx, handle);
}

/// What is drawn and named now.
fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| frames_of(window, cx)).unwrap()
}

fn move_to(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    let event = gpui_kit::MouseMoveEvent { position: gpui_kit::point(px(x), px(y)), pressed_button: None, modifiers: gpui_kit::Modifiers::none() };
    window.dispatch_event(gpui_kit::PlatformInput::MouseMove(event), cx);
}

/// A press and a let-go at a point of the window, by the real input path (the pointer comes there first, as a hand's does).
fn press_at(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    move_to(window, cx, x, y);
    let position = gpui_kit::point(px(x), px(y));
    let down = gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false };
    window.dispatch_event(gpui_kit::PlatformInput::MouseDown(down), cx);
    let up = gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 };
    window.dispatch_event(gpui_kit::PlatformInput::MouseUp(up), cx);
}

/// A press on the middle of what is drawn under `name`, and ONE frame after it.
fn press_on(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    let at = *boxes(cx, handle).get(name).unwrap_or_else(|| panic!("{name} is drawn"));
    cx.update_window(handle, |_, window, cx| press_at(window, cx, at.0 + at.2 / 2.0, at.1 + at.3 / 2.0)).unwrap();
    one_frame(cx, handle);
}

/// A turn of the wheel over a point of the window: `up` points towards the start of what is under it (a trackpad's finger going down).
fn wheel_at(window: &mut Window, cx: &mut App, x: f32, y: f32, up: f32) {
    let wheel = gpui_kit::PlatformInput::ScrollWheel(gpui_kit::ScrollWheelEvent {
        position: gpui_kit::point(px(x), px(y)),
        delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(up))),
        modifiers: gpui_kit::Modifiers::none(),
        touch_phase: gpui_kit::TouchPhase::Moved,
    });
    window.dispatch_event(wheel, cx);
}

/// From what height of the window to what height the row of the item `ix` was drawn.
fn row_of(view: &Entity<ChatView>, ix: usize, cx: &mut TestAppContext) -> Option<(f32, f32)> {
    cx.update(|cx| view.read(cx).spans.borrow().span_of(ix))
}

/// The window with six turns at its end, 560 points high: the strip is there (the Thread is taller than the box) and the fourth message, the
/// item 9, is in sight under the top of the box while the list is at its end and has nowhere to go for it.
fn at_the_end(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let (guard, handle, _terminal, view) = chat_window(cx, true, turns(6));
    size_to(cx, handle, 1280.0, 560.0);
    let drawn = boxes(cx, handle);
    assert!(drawn.contains_key("history-rail"), "the strip is there: {:?}", drawn.keys().collect::<Vec<_>>());
    assert_eq!(drawn["history-rail-active"], drawn["history-rail-dash-5"], "at its end the last message is the one that is read");
    let (top, bottom) = row_of(&view, 9, cx).expect("the fourth message is drawn");
    let (list, height) = (drawn["chat-transcript"].1, drawn["chat-transcript"].3);
    assert!(top >= list && bottom <= list + height, "the fourth message is in sight: {top}..{bottom} in {list}..{}", list + height);
    (guard, handle, view)
}

#[gpui_kit::test]
fn a_press_on_a_dash_of_a_message_that_is_in_sight_moves_the_mark_to_it_and_flashes_its_row_once(cx: &mut TestAppContext) {
    let (_guard, handle, view) = at_the_end(cx);
    let (top, bottom) = row_of(&view, 9, cx).expect("drawn");
    press_on(cx, handle, "history-rail-dash-3");
    let after = boxes(cx, handle);
    assert_eq!(after["history-rail-active"], after["history-rail-dash-3"], "the mark is at the message that was pressed: {:?}", after.keys().collect::<Vec<_>>());
    let (top_now, _) = row_of(&view, 9, cx).expect("still drawn");
    assert!((top_now - top).abs() <= 1.0, "the list had nowhere to go, so the press moved nothing: {top} then {top_now}");
    let flash = *after.get("history-rail-flash").unwrap_or_else(|| panic!("the row of the message flashes: {:?}", after.keys().collect::<Vec<_>>()));
    assert!(flash.3 >= 8.0 && flash.1 >= top - 0.5 && flash.1 + flash.3 <= bottom + 0.5, "over the row of the message, {top}..{bottom}: {flash:?}");
    // It is a wash that is over in a moment, once: the mark stays.
    crate::widgets::advance_clock(FLASH + Duration::from_millis(100));
    settle(cx, handle);
    let later = boxes(cx, handle);
    assert!(!later.contains_key("history-rail-flash"), "the wash is over: {:?}", later.keys().collect::<Vec<_>>());
    assert_eq!(later["history-rail-active"], later["history-rail-dash-3"], "and the mark stays where it was put");
}

#[gpui_kit::test]
fn a_press_on_a_row_of_the_panel_does_the_same(cx: &mut TestAppContext) {
    let (_guard, handle, view) = at_the_end(cx);
    let frame = boxes(cx, handle)["history-rail"];
    cx.update_window(handle, |_, window, cx| move_to(window, cx, frame.0 + frame.2 / 2.0, frame.1 + frame.3 / 2.0)).unwrap();
    settle(cx, handle);
    let open = boxes(cx, handle);
    assert_eq!(open["history-rail-marked"], open["history-rail-row-5"], "the panel marks the message that is read: it is the last");
    let (top, _) = row_of(&view, 9, cx).expect("drawn");
    press_on(cx, handle, "history-rail-row-3");
    let after = boxes(cx, handle);
    assert_eq!(after["history-rail-marked"], after["history-rail-row-3"], "the row that was pressed is marked");
    assert_eq!(after["history-rail-active"], after["history-rail-dash-3"], "and so is its dash");
    assert!(after.contains_key("history-rail-flash"), "and its message flashes: {:?}", after.keys().collect::<Vec<_>>());
    let (top_now, _) = row_of(&view, 9, cx).expect("still drawn");
    assert!((top_now - top).abs() <= 1.0, "with nothing moved: {top} then {top_now}");
}

#[gpui_kit::test]
fn a_message_that_is_not_in_sight_is_taken_to_and_does_not_flash(cx: &mut TestAppContext) {
    let (_guard, handle, view) = at_the_end(cx);
    assert!(row_of(&view, 0, cx).is_none_or(|(_, bottom)| bottom < boxes(cx, handle)["chat-transcript"].1), "the first message is not in sight at the end");
    press_on(cx, handle, "history-rail-dash-0");
    settle(cx, handle);
    let after = boxes(cx, handle);
    assert_eq!(after["history-rail-active"], after["history-rail-dash-0"], "the Thread went to the first message and it is the one that is read");
    assert!(!after.contains_key("history-rail-flash"), "a press that took the Thread somewhere is seen by that: {:?}", after.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn where_no_motion_is_wanted_the_mark_moves_and_nothing_flashes(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = at_the_end(cx);
    cx.update(|cx| {
        cx.set_reduce_motion(true);
        crate::widgets::follow_the_system(cx);
    });
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        press_on(cx, handle, "history-rail-dash-3");
        let after = boxes(cx, handle);
        assert_eq!(after["history-rail-active"], after["history-rail-dash-3"], "the mark is at the message that was pressed");
        assert!(!after.contains_key("history-rail-flash"), "with no motion there is no wash: {:?}", after.keys().collect::<Vec<_>>());
    }));
    cx.update(|cx| {
        cx.set_reduce_motion(false);
        crate::widgets::follow_the_system(cx);
    });
    if let Err(panic) = outcome {
        std::panic::resume_unwind(panic);
    }
}

#[gpui_kit::test]
fn the_mark_follows_the_reader_again_when_he_moves_the_thread(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = at_the_end(cx);
    press_on(cx, handle, "history-rail-dash-3");
    settle(cx, handle);
    let picked = boxes(cx, handle);
    assert_eq!(picked["history-rail-active"], picked["history-rail-dash-3"], "the press put the mark at the fourth message");
    // He goes to the start of the Thread with the wheel: the first message is the one that is read.
    cx.update_window(handle, |_, window, cx| wheel_at(window, cx, 600.0, 300.0, 3000.0)).unwrap();
    settle(cx, handle);
    let top = boxes(cx, handle);
    assert_eq!(top["history-rail-active"], top["history-rail-dash-0"], "at the start of the Thread the mark is at the first message");
    // And back to its end: the mark is at the last, and not where the press had put it. A list that went from one end to the other knows its
    // length a frame late, so he turns the wheel on more than once.
    for _ in 0..4 {
        cx.update_window(handle, |_, window, cx| wheel_at(window, cx, 600.0, 300.0, -3000.0)).unwrap();
        settle(cx, handle);
    }
    let end = boxes(cx, handle);
    assert_eq!(end["history-rail-active"], end["history-rail-dash-5"], "at its end again the mark is at the last message");
}
