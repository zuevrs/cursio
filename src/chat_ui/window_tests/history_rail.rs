//! The strip at the side of a Thread, in a real window of GPUI's test context: where it stands, when it hides, where a press on it goes and
//! that a move of the pointer over it asks for no frame. The input is the window's own (`dispatch_event`), never a call of the view.

use super::*;
use crate::chat_ui::history_rail::{FRAME, TRACK, hides_below};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;

type Boxes = BTreeMap<String, (f32, f32, f32, f32)>;

/// `count` turns as the window hears them: a message of the person (its text is `message N`), an answer of `paragraphs` paragraphs and the
/// end of the turn. His messages are the items 0, 3, 6 and so on.
fn turns(count: usize, paragraphs: usize) -> Vec<Event> {
    let mut said = Vec::new();
    for n in 0..count {
        said.push(Event::User { text: format!("message {n}"), queued: false, files: Vec::new() });
        let answer: Vec<String> = (0..paragraphs).map(|line| format!("Answer {n}, paragraph {line}: what was found in the files, in a few words.")).collect();
        said.push(Event::Said { text: answer.join("\n\n"), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

/// The window drawn until what the strip measures has settled. The first frame knows neither how big the pane is nor where the person is
/// reading, and the strip asks for another when it has measured (a `defer` runs when the update that drew the frame is over, so each round
/// is an update of its own, as each frame of the app is).
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..4 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
    }
}

/// The window made `width` x `height` points and settled.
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

/// How many dashes the strip draws.
fn dashes_in(boxes: &Boxes) -> usize {
    boxes.keys().filter(|name| name.starts_with("history-rail-dash-")).count()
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

/// Where the row of the item `ix` begins, in points under the top of the list; none where it was not drawn.
fn row_under_top(view: &Entity<ChatView>, ix: usize, cx: &App) -> Option<f32> {
    let spans = view.read(cx).spans.borrow();
    spans.span_of(ix).map(|(top, _)| top - spans.top())
}

#[gpui_kit::test]
fn the_strip_has_a_dash_for_each_message_of_the_person_in_a_frame_at_the_pane_edge_and_not_for_more(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(6, 5));
    size_to(cx, handle, 1280.0, 700.0);
    let drawn = boxes(cx, handle);
    assert!(drawn.contains_key("history-rail"), "the strip is there: {:?}", drawn.keys().collect::<Vec<_>>());
    assert_eq!(dashes_in(&drawn), 6, "one dash for each message of his: {:?}", drawn.keys().collect::<Vec<_>>());
    let frame = drawn["history-rail"];
    assert_eq!(frame.2, FRAME, "the frame is {FRAME} points wide: {frame:?}");
    assert!(frame.2 >= crate::controls::HIT && frame.3 >= crate::controls::HIT, "and a thumb finds {} points each way: {frame:?}", crate::controls::HIT);
    assert!((frame.0 + frame.2 - (1280.0 - TRACK)).abs() <= 0.5, "it ends where the scroll bar's track begins: {frame:?}");
    // Each dash is inside the frame, one under the other, and the last one is the one that is read while the Thread is at its end.
    for k in 0..6 {
        let dash = drawn[&format!("history-rail-dash-{k}")];
        assert!(dash.0 >= frame.0 && dash.0 + dash.2 <= frame.0 + frame.2 && dash.1 >= frame.1 && dash.1 + dash.3 <= frame.1 + frame.3, "dash {k} is in the frame: {dash:?} in {frame:?}");
        if k > 0 {
            assert!(dash.1 > drawn[&format!("history-rail-dash-{}", k - 1)].1, "the dashes go down in the order of the messages");
        }
    }
    assert_eq!(drawn["history-rail-active"], drawn["history-rail-dash-5"], "at the end of the Thread the last message is the one that is read");
    assert!(drawn["history-rail-active"].2 > drawn["history-rail-dash-4"].2, "the one that is read is longer than the others");
}

#[gpui_kit::test]
fn a_press_on_the_strip_goes_to_the_nearest_of_his_messages(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, turns(12, 6));
    size_to(cx, handle, 1280.0, 700.0);
    let drawn = boxes(cx, handle);
    assert_eq!(dashes_in(&drawn), 12);
    let (x, y4) = {
        let dash = drawn["history-rail-dash-4"];
        (dash.0 + dash.2 / 2.0, dash.1 + dash.3 / 2.0)
    };
    // A press a little under the middle of the fifth dash is still nearest to it, and not to the sixth.
    cx.update_window(handle, |_, window, cx| press_at(window, cx, x, y4 + 3.0)).unwrap();
    settle(cx, handle);
    let at = cx.update_window(handle, |_, _, cx| row_under_top(&view, 12, cx)).unwrap();
    let at = at.expect("his fifth message (the item 12) is drawn: the Thread went to it");
    assert!((at - S4).abs() <= 2.0, "it lands where a row lands under the top of the list, {S4} points: {at}");
    let after = boxes(cx, handle);
    assert_eq!(after["history-rail-active"], after["history-rail-dash-4"], "and it is the one that is read now");
    // Between two dashes the nearer wins: a little under the middle of the eighth and the ninth, which is nearer to the ninth.
    let (y7, y8) = {
        let (seventh, eighth) = (after["history-rail-dash-7"], after["history-rail-dash-8"]);
        (seventh.1 + seventh.3 / 2.0, eighth.1 + eighth.3 / 2.0)
    };
    cx.update_window(handle, |_, window, cx| press_at(window, cx, x, (y7 + y8) / 2.0 + 1.0)).unwrap();
    settle(cx, handle);
    let (eighth, ninth) = cx.update_window(handle, |_, _, cx| (row_under_top(&view, 21, cx), row_under_top(&view, 24, cx))).unwrap();
    assert!(ninth.is_some_and(|top| (top - S4).abs() <= 2.0), "a press nearer to the ninth dash goes to the ninth message (the item 24): {eighth:?} {ninth:?}");
}

#[gpui_kit::test]
fn the_strip_is_not_drawn_in_a_pane_narrower_than_876(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(6, 5));
    assert_eq!(hides_below(), 876.0, "780 of the column and 2 x (16 + 28 + 4) of the strip's room on each side");
    size_to(cx, handle, 875.0, 700.0);
    let narrow = boxes(cx, handle);
    assert!(!narrow.contains_key("history-rail") && dashes_in(&narrow) == 0, "at 875 there is no strip: {:?}", narrow.keys().filter(|name| name.starts_with("history")).collect::<Vec<_>>());
    size_to(cx, handle, 876.0, 700.0);
    let exact = boxes(cx, handle);
    assert!(exact.contains_key("history-rail"), "at 876 there is: {:?}", exact.keys().collect::<Vec<_>>());
    size_to(cx, handle, 560.0, 700.0);
    assert!(!boxes(cx, handle).contains_key("history-rail"), "at 560 there is none");
}

#[gpui_kit::test]
fn a_thread_of_fewer_than_three_messages_has_no_strip_and_one_of_three_has_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, turns(2, 12));
    size_to(cx, handle, 1280.0, 700.0);
    assert!(!boxes(cx, handle).contains_key("history-rail"), "two messages are no strip");
    // The third comes while the window is open.
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&turns(1, 12), cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
    settle(cx, handle);
    let three = boxes(cx, handle);
    assert!(three.contains_key("history-rail") && dashes_in(&three) == 3, "three are: {:?}", three.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_thread_that_fits_on_one_screen_has_no_strip_and_has_it_when_the_window_is_too_low_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(3, 1));
    size_to(cx, handle, 1280.0, 1100.0);
    assert!(!boxes(cx, handle).contains_key("history-rail"), "all of it is in view: there is nothing to move through");
    size_to(cx, handle, 1280.0, 420.0);
    assert!(boxes(cx, handle).contains_key("history-rail"), "in a low window it is not all in view");
    size_to(cx, handle, 1280.0, 1100.0);
    assert!(!boxes(cx, handle).contains_key("history-rail"), "and when the window is tall again it goes");
}

#[gpui_kit::test]
fn a_queued_message_is_not_a_dash(cx: &mut TestAppContext) {
    let mut said = turns(3, 8);
    said.push(Event::Working { doing: Some("thinking".into()), secs: 0 });
    said.push(Event::User { text: "and then this".into(), queued: true, files: Vec::new() });
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    size_to(cx, handle, 1280.0, 700.0);
    assert_eq!(dashes_in(&boxes(cx, handle)), 3, "the message that waits has no row yet, and no dash");
}

#[gpui_kit::test]
fn a_wide_window_keeps_the_strip_at_the_pane_edge_and_a_docked_ask_takes_it_up_and_never_under_the_card(cx: &mut TestAppContext) {
    let ask = Event::Ask {
        id: 7,
        what: AskKind::Question,
        title: "Which parts?".into(),
        details: vec![],
        offers: vec!["Docs".into(), "Tests".into(), "Lint".into(), "Everything else".into()],
        shape: chat::Shape::default(),
    };
    let (_guard, handle, terminal, view) = chat_window(cx, true, turns(8, 6));
    size_to(cx, handle, 1800.0, 900.0);
    let wide = boxes(cx, handle);
    let (frame, room) = (wide["history-rail"], wide["chat-transcript"]);
    assert!((frame.0 + frame.2 - (1800.0 - TRACK)).abs() <= 0.5, "on a wide window the strip is at the pane's edge and not at the column's: {frame:?}");
    let middle = |frame: (f32, f32, f32, f32), room: (f32, f32, f32, f32)| (frame.1 + frame.3 / 2.0) - (room.1 + room.3 / 2.0);
    assert!(middle(frame, room).abs() <= 1.0, "it is centred in the room that the transcript has: {frame:?} in {room:?}");
    // The agent asks, and the card is docked over the field.
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[ask], cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
    settle(cx, handle);
    let docked = boxes(cx, handle);
    let (frame_then, room_then) = (docked["history-rail"], docked["chat-transcript"]);
    assert!(room_then.3 < room.3 - 40.0, "the card takes room from the transcript: {room_then:?} for {room:?}");
    assert!(frame_then.1 + frame_then.3 <= room_then.1 + room_then.3 + 0.5, "the strip is not under the card: {frame_then:?} in {room_then:?}");
    assert!(frame_then.1 + frame_then.3 / 2.0 < frame.1 + frame.3 / 2.0, "and it went up with the room: {frame_then:?} for {frame:?}");
    assert!(middle(frame_then, room_then).abs() <= 1.0, "centred in what is left: {frame_then:?} in {room_then:?}");
}

#[gpui_kit::test]
fn a_move_of_the_pointer_over_the_strip_does_not_draw_the_thread(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, turns(8, 6));
    size_to(cx, handle, 1280.0, 700.0);
    let drawn = boxes(cx, handle);
    let frame = drawn["history-rail"];
    let (thread, rail) = (Rc::new(Cell::new(0usize)), Rc::new(Cell::new(0usize)));
    let rail_view = view.read_with(cx, |view, _| view.rail.clone());
    let subscriptions = cx.update(|cx| {
        let (a, b) = (thread.clone(), rail.clone());
        [cx.observe(&view, move |_, _| a.set(a.get() + 1)), cx.observe(&rail_view, move |_, _| b.set(b.get() + 1))]
    });
    // The pointer comes onto the strip: that is one change of what is drawn (the dashes get lighter ink), and so one frame.
    cx.update_window(handle, |_, window, cx| {
        move_to(window, cx, frame.0 + frame.2 / 2.0, frame.1 + 8.0);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(rail.get(), 1, "the pointer coming onto the strip asks for one frame");
    thread.set(0);
    rail.set(0);
    // It moves about inside it: nothing changes, so nothing is asked for, of the strip or of the Thread.
    cx.update_window(handle, |_, window, cx| {
        for step in 0..24 {
            move_to(window, cx, frame.0 + 3.0 + (step % 5) as f32 * 4.0, frame.1 + 4.0 + step as f32 * ((frame.3 - 8.0) / 24.0));
        }
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!((thread.get(), rail.get()), (0, 0), "24 moves over the strip ask for no frame: the Thread was told {} times and the strip {}", thread.get(), rail.get());
    // And it leaves: one more change.
    cx.update_window(handle, |_, window, cx| {
        move_to(window, cx, frame.0 - 200.0, frame.1 + 8.0);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(rail.get(), 1, "the pointer leaving it asks for one frame");
    drop(subscriptions);
}
