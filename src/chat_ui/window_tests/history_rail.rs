//! The strip at the side of a Thread, in a real window of GPUI's test context: where it stands, when it hides, where a press on it goes and
//! that a move of the pointer over it asks for no frame. The input is the window's own (`dispatch_event`), never a call of the view.

use super::*;
use crate::chat_ui::history_rail::{FRAME, GAP, HEAD, INSET, NARROWEST, PANEL, ROW_H};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

type Boxes = BTreeMap<String, (f32, f32, f32, f32)>;

/// Where the pointer is parked to be off the strip and off its panel, which stands over the first 340 points of the pane: in the words of a window
/// of 1280, where the column is in the middle and its right part is clear of both.
const AWAY: f32 = 1000.0;

/// `count` turns as the window hears them: a message of the person (its text is `message N`), an answer of `paragraphs` paragraphs and the
/// end of the turn. His messages are the items 0, 3, 6 and so on.
fn turns(count: usize, paragraphs: usize) -> Vec<Event> {
    chatty(count, 1, paragraphs)
}

/// `count` turns that each have `answers` answers of `paragraphs` paragraphs between the message of the person and the end of the turn
/// (an agent that says something, works and says more): a turn is `answers + 2` items, his message first.
fn chatty(count: usize, answers: usize, paragraphs: usize) -> Vec<Event> {
    let mut said = Vec::new();
    for n in 0..count {
        said.push(Event::User { text: format!("message {n}"), queued: false, files: Vec::new() });
        for a in 0..answers {
            let answer: Vec<String> = (0..paragraphs).map(|line| format!("Answer {n}.{a}, paragraph {line}: what was found in the files, in a few words.")).collect();
            said.push(Event::Said { text: answer.join("\n\n"), fresh: true });
        }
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
    assert!((frame.0 - INSET).abs() <= 0.5, "it begins {INSET} points from the pane's left edge: {frame:?}");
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

// Mended for T3-1 (the owner's call of the third audit): the strip was gone under 876 points, and is gone under 400 now; the pane that was
// the edge of the old rule, 875, has the strip, and 560, which had none, has it too. What it does in a narrow pane is `strip_narrow`.
#[gpui_kit::test]
fn the_strip_is_not_drawn_in_a_pane_narrower_than_400(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(6, 5));
    assert_eq!(NARROWEST, 400.0, "336 points of words are left at 400, a line of about 45 characters");
    size_to(cx, handle, 399.0, 700.0);
    let narrow = boxes(cx, handle);
    assert!(!narrow.contains_key("history-rail") && dashes_in(&narrow) == 0, "at 399 there is no strip: {:?}", narrow.keys().filter(|name| name.starts_with("history")).collect::<Vec<_>>());
    size_to(cx, handle, 400.0, 700.0);
    let exact = boxes(cx, handle);
    assert!(exact.contains_key("history-rail"), "at 400 there is: {:?}", exact.keys().collect::<Vec<_>>());
    size_to(cx, handle, 875.0, 700.0);
    assert!(boxes(cx, handle).contains_key("history-rail"), "at 875, which the old rule hid, there is one");
    size_to(cx, handle, 320.0, 700.0);
    assert!(!boxes(cx, handle).contains_key("history-rail"), "at 320, the least a pane can be, there is none");
}

#[gpui_kit::test]
fn a_thread_of_one_message_has_no_strip_and_the_second_message_makes_one_of_two_dashes(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, turns(1, 12));
    size_to(cx, handle, 1280.0, 700.0);
    assert!(!boxes(cx, handle).contains_key("history-rail"), "a message alone is no strip");
    // The second comes while the window is open.
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&turns(1, 12), cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
    settle(cx, handle);
    let two = boxes(cx, handle);
    assert!(two.contains_key("history-rail") && dashes_in(&two) == 2, "two are: {:?}", two.keys().collect::<Vec<_>>());
    // The Thread is at its end, so the second is the one that is read, and it is the longer of the two: two dashes of one length would read
    // as an equals sign, and say nothing of where the person is.
    assert_eq!(two["history-rail-active"], two["history-rail-dash-1"], "the second is read at the end of the Thread");
    assert!(two["history-rail-dash-1"].2 > two["history-rail-dash-0"].2, "and it is longer than the first: {:?}", two);
}

#[gpui_kit::test]
fn a_press_on_either_dash_of_two_goes_to_its_message_and_the_longer_dash_follows_it(cx: &mut TestAppContext) {
    // Two messages with answers that do not fit one screen, the second tall enough for its row to be brought to the top: the strip is there,
    // and each dash is a place to go to.
    let (_guard, handle, _terminal, view) = chat_window(cx, true, turns(2, 40));
    size_to(cx, handle, 1280.0, 700.0);
    let drawn = boxes(cx, handle);
    assert_eq!(dashes_in(&drawn), 2, "{:?}", drawn.keys().collect::<Vec<_>>());
    let centre = |dash: (f32, f32, f32, f32)| (dash.0 + dash.2 / 2.0, dash.1 + dash.3 / 2.0);
    let (x, y0) = centre(drawn["history-rail-dash-0"]);
    cx.update_window(handle, |_, window, cx| press_at(window, cx, x, y0)).unwrap();
    settle(cx, handle);
    let first = cx.update_window(handle, |_, _, cx| row_under_top(&view, 0, cx)).unwrap();
    assert!(first.is_some_and(|top| (top - S4).abs() <= 2.0), "a press on the first dash goes to his first message (the item 0): {first:?}");
    let after = boxes(cx, handle);
    assert_eq!(after["history-rail-active"], after["history-rail-dash-0"], "and the first is the one that is read now");
    let (x, y1) = centre(after["history-rail-dash-1"]);
    cx.update_window(handle, |_, window, cx| press_at(window, cx, x, y1)).unwrap();
    settle(cx, handle);
    let second = cx.update_window(handle, |_, _, cx| row_under_top(&view, 3, cx)).unwrap();
    assert!(second.is_some_and(|top| (top - S4).abs() <= 2.0), "a press on the second goes to his second message (the item 3): {second:?}");
    let last = boxes(cx, handle);
    assert_eq!(last["history-rail-active"], last["history-rail-dash-1"], "and the second is the one that is read now");
}

#[gpui_kit::test]
fn a_thread_that_fits_on_one_screen_has_no_strip_and_has_it_when_the_window_is_too_low_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(3, 1));
    size_to(cx, handle, 1280.0, 1100.0);
    assert!(!boxes(cx, handle).contains_key("history-rail"), "all of it is in view: there is nothing to move through");
    // The field is one row of 44 and not the 80 that it was, so the window that is too low for three short turns is 36 lower than it was (420 then).
    size_to(cx, handle, 1280.0, 360.0);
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
    assert!((frame.0 - INSET).abs() <= 0.5, "on a wide window the strip is at the pane's left edge and not at the column's: {frame:?}");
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

// ---- the panel ---------------------------------------------------------------------------------------------------------------------

/// The pointer comes onto the middle of the frame, and the window settles.
fn point_on_the_strip(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let frame = boxes(cx, handle)["history-rail"];
    cx.update_window(handle, |_, window, cx| move_to(window, cx, frame.0 + frame.2 / 2.0, frame.1 + frame.3 / 2.0)).unwrap();
    settle(cx, handle);
}

/// A press by the real input path on the middle of what is drawn under `name`.
fn press_on(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    let at = *boxes(cx, handle).get(name).unwrap_or_else(|| panic!("{name} is drawn"));
    cx.update_window(handle, |_, window, cx| press_at(window, cx, at.0 + at.2 / 2.0, at.1 + at.3 / 2.0)).unwrap();
    settle(cx, handle);
}

/// The names that the panel draws.
fn panel_names(boxes: &Boxes) -> Vec<String> {
    boxes.keys().filter(|name| name.starts_with("history-rail-panel") || name.starts_with("history-rail-row-") || name.starts_with("history-rail-tab-")).cloned().collect()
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

#[gpui_kit::test]
fn a_pointer_on_the_strip_opens_a_panel_of_292_points_with_a_row_for_each_message_and_it_goes_after_the_pointer_has_left(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(8, 6));
    size_to(cx, handle, 1280.0, 800.0);
    let rest = boxes(cx, handle);
    assert!(panel_names(&rest).is_empty(), "nothing is open at rest: {:?}", panel_names(&rest));
    let (frame, room) = (rest["history-rail"], rest["chat-transcript"]);
    point_on_the_strip(cx, handle);
    let open = boxes(cx, handle);
    let panel = open["history-rail-panel"];
    assert_eq!(panel.2, PANEL, "the panel is {PANEL} points wide: {panel:?}");
    assert!((panel.0 - (frame.0 + frame.2) - GAP).abs() <= 0.5, "it is {GAP} points to the right of the frame, the way the pointer crosses: {panel:?} {frame:?}");
    assert!((panel.1 + panel.3 / 2.0 - (room.1 + room.3 / 2.0)).abs() <= 1.0, "it is centred in the room that the transcript has: {panel:?} in {room:?}");
    assert_eq!(panel.3, HEAD + 8.0 * ROW_H + 2.0 * S1, "the head, a row for each of the eight messages and the air under them: {panel:?}");
    for n in 0..8 {
        let row = open.get(&format!("history-rail-row-{n}")).unwrap_or_else(|| panic!("row {n} is drawn: {:?}", panel_names(&open)));
        assert_eq!((row.2, row.3), (PANEL - 2.0 * S1, ROW_H), "a row is as wide as the panel less its air, and {ROW_H} high: {row:?}");
        assert!(row.1 >= panel.1 + HEAD - 0.5 && row.1 + row.3 <= panel.1 + panel.3, "row {n} is under the head and inside the panel");
    }
    assert!(open.contains_key("history-rail-tab-you") && open.contains_key("history-rail-tab-agent"), "the two tabs: {:?}", panel_names(&open));
    assert_eq!(open["history-rail-marked"], open["history-rail-row-7"], "at the end of the Thread the row of the last message is the one that is marked");
    // The pointer crosses to the panel: it stays.
    cx.update_window(handle, |_, window, cx| move_to(window, cx, panel.0 + panel.2 / 2.0, panel.1 + panel.3 / 2.0)).unwrap();
    settle(cx, handle);
    assert!(boxes(cx, handle).contains_key("history-rail-panel"), "the pointer is on the panel: it stays");
    // It leaves: the panel stays a moment (a hand slips), and goes.
    cx.update_window(handle, |_, window, cx| move_to(window, cx, AWAY, 300.0)).unwrap();
    settle(cx, handle);
    assert!(boxes(cx, handle).contains_key("history-rail-panel"), "it does not go in the very frame that the pointer left");
    cx.executor().advance_clock(Duration::from_millis(400));
    settle(cx, handle);
    assert!(panel_names(&boxes(cx, handle)).is_empty(), "and then it is gone: {:?}", panel_names(&boxes(cx, handle)));
}

#[gpui_kit::test]
fn where_no_motion_is_wanted_the_panel_goes_in_the_frame_that_the_pointer_leaves(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(8, 6));
    size_to(cx, handle, 1280.0, 800.0);
    cx.update(|cx| {
        cx.set_reduce_motion(true);
        crate::widgets::follow_the_system(cx);
    });
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        point_on_the_strip(cx, handle);
        assert!(boxes(cx, handle).contains_key("history-rail-panel"));
        cx.update_window(handle, |_, window, cx| move_to(window, cx, AWAY, 300.0)).unwrap();
        settle(cx, handle);
        assert!(panel_names(&boxes(cx, handle)).is_empty(), "with no motion it is gone at once: {:?}", panel_names(&boxes(cx, handle)));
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
fn the_row_that_is_marked_follows_the_message_that_is_read_and_a_press_on_a_row_goes_there(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, turns(12, 6));
    size_to(cx, handle, 1280.0, 700.0);
    // He reads the fifth message: a press on its dash takes the Thread there.
    let dash = boxes(cx, handle)["history-rail-dash-4"];
    cx.update_window(handle, |_, window, cx| press_at(window, cx, dash.0 + dash.2 / 2.0, dash.1 + dash.3 / 2.0)).unwrap();
    settle(cx, handle);
    let open = boxes(cx, handle);
    assert!(open.contains_key("history-rail-panel"), "the pointer is still on the strip: the panel is up");
    assert_eq!(open["history-rail-marked"], open["history-rail-row-4"], "the row of the message that is read is marked: {:?}", panel_names(&open));
    // A press on the row of the tenth message goes there, and the panel stays for the next one.
    let row = open.get("history-rail-row-9").copied().unwrap_or_else(|| panic!("row 9 is drawn: {:?}", panel_names(&open)));
    cx.update_window(handle, |_, window, cx| press_at(window, cx, row.0 + row.2 / 2.0, row.1 + row.3 / 2.0)).unwrap();
    settle(cx, handle);
    let at = cx.update_window(handle, |_, _, cx| row_under_top(&view, 27, cx)).unwrap();
    assert!(at.is_some_and(|top| (top - S4).abs() <= 2.0), "the Thread went to the tenth message (the item 27): {at:?}");
    let after = boxes(cx, handle);
    assert!(after.contains_key("history-rail-panel"), "the panel is still up");
    assert_eq!(after["history-rail-marked"], after["history-rail-row-9"], "and its row is marked now");
    assert_eq!(after["history-rail-active"], after["history-rail-dash-9"], "as is its dash");
}

#[gpui_kit::test]
fn the_dash_that_is_read_follows_the_wheel(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(12, 6));
    size_to(cx, handle, 1280.0, 700.0);
    assert_eq!(boxes(cx, handle)["history-rail-active"], boxes(cx, handle)["history-rail-dash-11"], "at the end it is the last");
    cx.update_window(handle, |_, window, cx| wheel_at(window, cx, 600.0, 300.0, 1400.0)).unwrap();
    settle(cx, handle);
    let after = boxes(cx, handle);
    assert!(after.contains_key("history-rail-active"), "the strip is still there");
    let read = (0..12).find(|k| after[&format!("history-rail-dash-{k}")] == after["history-rail-active"]).expect("one of them is the one that is read");
    assert!(read < 11, "about a turn and a half up the one that is read is an earlier one: {read}");
}

#[gpui_kit::test]
fn the_panel_lists_every_message_of_a_thread_of_500_and_builds_only_the_rows_in_sight(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(500, 1));
    size_to(cx, handle, 1280.0, 900.0);
    point_on_the_strip(cx, handle);
    let open = boxes(cx, handle);
    let rows: Vec<usize> = open.keys().filter_map(|name| name.strip_prefix("history-rail-row-")?.parse().ok()).collect();
    assert!(!rows.is_empty() && rows.len() <= 24, "only what is in sight is built: {} rows", rows.len());
    assert_eq!(rows.iter().max(), Some(&499), "the last message is one of them, since the Thread is at its end: {rows:?}");
    // The list is as long as the Thread: the wheel over it takes it up through the messages (500 rows of 40 points).
    let panel = open["history-rail-panel"];
    cx.update_window(handle, |_, window, cx| wheel_at(window, cx, panel.0 + panel.2 / 2.0, panel.1 + panel.3 / 2.0, 12_000.0)).unwrap();
    settle(cx, handle);
    let up: Vec<usize> = boxes(cx, handle).keys().filter_map(|name| name.strip_prefix("history-rail-row-")?.parse().ok()).collect();
    assert!(up.iter().all(|n| *n < 499 - 200) && !up.is_empty() && up.len() <= 24, "300 points of the wheel's 12,000 are 300 rows up: {up:?}");
}

#[gpui_kit::test]
fn a_message_older_than_the_built_part_is_shown_after_a_press_on_its_row(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, turns(500, 1));
    size_to(cx, handle, 1280.0, 900.0);
    assert!(view.read_with(cx, |view, _| view.from) > 0, "a Thread of 1,500 items is built from its last rows on");
    point_on_the_strip(cx, handle);
    let panel = boxes(cx, handle)["history-rail-panel"];
    // The wheel takes the list to its top, where the first message is.
    cx.update_window(handle, |_, window, cx| wheel_at(window, cx, panel.0 + panel.2 / 2.0, panel.1 + panel.3 / 2.0, 400_000.0)).unwrap();
    settle(cx, handle);
    let open = boxes(cx, handle);
    let row = open.get("history-rail-row-0").copied().unwrap_or_else(|| panic!("the first message is in sight: {:?}", panel_names(&open)));
    cx.update_window(handle, |_, window, cx| press_at(window, cx, row.0 + row.2 / 2.0, row.1 + row.3 / 2.0)).unwrap();
    settle(cx, handle);
    settle(cx, handle);
    assert_eq!(view.read_with(cx, |view, _| view.from), 0, "the earlier rows were built first");
    let at = cx.update_window(handle, |_, _, cx| row_under_top(&view, 0, cx)).unwrap();
    assert!(at.is_some_and(|top| (top - S4).abs() <= 2.0), "and the first message landed under the top of the list: {at:?}");
}

#[gpui_kit::test]
fn the_way_to_the_earlier_rows_pressed_while_the_panel_is_up_leaves_the_panel_up_and_the_dash_that_is_read_follows_the_list(cx: &mut TestAppContext) {
    // Each turn is three items, so his message n is the item 3n.
    let (_guard, handle, _terminal, view) = chat_window(cx, true, turns(500, 1));
    size_to(cx, handle, 1280.0, 900.0);
    let from = view.read_with(cx, |view, _| view.from);
    assert!(from > 0, "a Thread of 1,500 items is built from its last rows on");
    // He has read up to the row that was the first of the built ones (the list builds earlier rows by itself as it nears them), and the keyboard
    // is on the strip, so that the panel is up without the pointer.
    for _ in 0..60 {
        if cx.update_window(handle, |_, _, cx| row_under_top(&view, from, cx)).unwrap().is_some_and(|top| top <= 100.0) {
            break;
        }
        cx.update_window(handle, |_, window, cx| wheel_at(window, cx, 400.0, 400.0, 5_000.0)).unwrap();
        settle(cx, handle);
    }
    assert!(cx.update_window(handle, |_, _, cx| row_under_top(&view, from, cx)).unwrap().is_some_and(|top| top <= 100.0), "the first of the built rows is in sight, under the pill");
    keyboard_in_the_field(cx, handle, &view);
    key(cx, handle, "shift-tab");
    let marked_row = |found: &Boxes| {
        let marked = *found.get("history-rail-marked")?;
        found.iter().find_map(|(name, at)| (*at == marked).then(|| name.strip_prefix("history-rail-row-")?.parse::<usize>().ok()).flatten())
    };
    // The first item that has a row in sight: the message that is read is that one, or the one of the turn that it is a part of.
    let first_in_sight = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, _, cx| view.read(cx).spans.borrow().rows().first().map(|(item, ..)| *item)).unwrap().expect("rows are in sight")
    };
    let before = boxes(cx, handle);
    assert!(before.contains_key("history-rail-panel"), "the panel is up for the keyboard: {:?}", panel_names(&before));
    let read = marked_row(&before).unwrap_or_else(|| panic!("a row is marked: {:?}", panel_names(&before)));
    assert!((3 * read).abs_diff(first_in_sight(cx)) <= 3, "the message that is read is the one at the top of the list: {read} for the item {}", first_in_sight(cx));
    // The pill "Show earlier" is pressed by hand here, with the reader below the top of the list: the rows above the built ones are built and the
    // list is put on the row that was the first of them (what the pill does for a reader at the top). The panel is a list of the messages of the
    // log, which the rows that are built do not change; what the strip must do is read the list as it is after that.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show_earlier(false, cx))).unwrap();
    settle(cx, handle);
    settle(cx, handle);
    assert!(view.read_with(cx, |view, _| view.from) < from, "more of the earlier rows were built");
    let after = boxes(cx, handle);
    assert!(after.contains_key("history-rail-panel"), "the panel is still up: {:?}", panel_names(&after));
    let now = marked_row(&after).unwrap_or_else(|| panic!("a row is marked: {:?}", panel_names(&after)));
    assert!((3 * now).abs_diff(first_in_sight(cx)) <= 3, "and the row that is marked is the message at the top of the list as it is now: {now} for the item {}", first_in_sight(cx));
    assert_eq!(dashes_in(&after), dashes_in(&before), "the stack of dashes is as it was");
}

#[gpui_kit::test]
fn a_panel_that_is_up_keeps_its_row_marked_while_an_answer_grows_and_shows_the_row_of_a_new_message_when_one_comes(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, turns(12, 6));
    size_to(cx, handle, 1280.0, 700.0);
    let dash = boxes(cx, handle)["history-rail-dash-3"];
    cx.update_window(handle, |_, window, cx| press_at(window, cx, dash.0 + dash.2 / 2.0, dash.1 + dash.3 / 2.0)).unwrap();
    settle(cx, handle);
    let up = boxes(cx, handle);
    assert_eq!(up["history-rail-marked"], up["history-rail-row-3"], "the press marked the row of his fourth message: {:?}", panel_names(&up));
    // An answer grows at the end of the Thread, far under where he reads: the panel is as it was.
    let more = vec![
        Event::Said { text: "Another paragraph, long after the fourth message.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&more, cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
    settle(cx, handle);
    let grown = boxes(cx, handle);
    assert_eq!(dashes_in(&grown), 12, "an answer is no dash");
    assert_eq!(grown["history-rail-marked"], grown["history-rail-row-3"], "and the row that was marked is marked still");
    // A new message of his takes the Thread to its end: it has a dash and a row, the row is marked, and the panel's list shows it.
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&turns(1, 6), cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
    settle(cx, handle);
    let after = boxes(cx, handle);
    assert!(after.contains_key("history-rail-panel") && after.contains_key("history-rail-dash-12"), "the new message has a dash and the panel is still up: {:?}", panel_names(&after));
    assert_eq!(after["history-rail-marked"], after["history-rail-row-12"], "its row is the one that is marked now, and it is in sight: {:?}", panel_names(&after));
}

#[gpui_kit::test]
fn a_thread_that_is_cleared_while_the_panel_is_up_takes_the_strip_and_the_panel_with_it_and_a_new_one_starts_closed(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, turns(8, 6));
    size_to(cx, handle, 1280.0, 700.0);
    point_on_the_strip(cx, handle);
    assert!(boxes(cx, handle).contains_key("history-rail-panel"));
    let mut again = vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s2".into()) }];
    again.extend(turns(1, 12));
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&again, cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
    settle(cx, handle);
    let cleared = boxes(cx, handle);
    assert!(!cleared.contains_key("history-rail") && panel_names(&cleared).is_empty(), "a message alone is no strip, and no panel: {:?}", panel_names(&cleared));
    // A second comes, the pointer having gone to the text: the strip is back and the panel is not up.
    cx.update_window(handle, |_, window, cx| move_to(window, cx, AWAY, 300.0)).unwrap();
    settle(cx, handle);
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&turns(1, 12), cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
    settle(cx, handle);
    let back = boxes(cx, handle);
    assert!(back.contains_key("history-rail") && panel_names(&back).is_empty(), "the strip is back and shut: {:?}", panel_names(&back));
}

// Mended for T3-1: the strip is gone under 400 points now (it was 876), so the pane is made 380 wide and not 800.
#[gpui_kit::test]
fn a_pane_that_is_made_narrower_than_400_while_the_panel_is_up_closes_it_and_it_stays_shut_when_the_pane_is_wide_again(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(8, 6));
    size_to(cx, handle, 1280.0, 800.0);
    point_on_the_strip(cx, handle);
    assert!(boxes(cx, handle).contains_key("history-rail-panel"));
    size_to(cx, handle, 380.0, 800.0);
    let narrow = boxes(cx, handle);
    assert!(!narrow.contains_key("history-rail") && panel_names(&narrow).is_empty(), "nothing at 380: {:?}", panel_names(&narrow));
    size_to(cx, handle, 1280.0, 800.0);
    let wide = boxes(cx, handle);
    assert!(wide.contains_key("history-rail") && panel_names(&wide).is_empty(), "wide again, the strip is there and the panel is not (the pointer is not on it): {:?}", panel_names(&wide));
}

#[gpui_kit::test]
fn escape_shuts_a_panel_that_the_pointer_opened_and_it_comes_again_when_the_pointer_has_been_away(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, turns(8, 6));
    size_to(cx, handle, 1280.0, 800.0);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.focus.focus(window, cx))).unwrap();
    point_on_the_strip(cx, handle);
    assert!(boxes(cx, handle).contains_key("history-rail-panel"));
    cx.update_window(handle, |_, window, cx| window.press("escape", cx)).unwrap();
    settle(cx, handle);
    assert!(panel_names(&boxes(cx, handle)).is_empty(), "Escape shuts it");
    // The pointer moves about on the strip: it stays shut.
    let frame = boxes(cx, handle)["history-rail"];
    cx.update_window(handle, |_, window, cx| move_to(window, cx, frame.0 + 6.0, frame.1 + 12.0)).unwrap();
    settle(cx, handle);
    assert!(panel_names(&boxes(cx, handle)).is_empty(), "and it stays shut while the pointer is on the strip");
    // It leaves and comes back: the panel is up again.
    cx.update_window(handle, |_, window, cx| move_to(window, cx, AWAY, 300.0)).unwrap();
    settle(cx, handle);
    cx.executor().advance_clock(Duration::from_millis(400));
    point_on_the_strip(cx, handle);
    assert!(boxes(cx, handle).contains_key("history-rail-panel"), "the pointer came back: the panel is up again");
}

#[gpui_kit::test]
fn the_agents_tab_lists_the_answers_marks_the_last_one_that_is_read_and_a_press_on_a_row_goes_to_that_answer(cx: &mut TestAppContext) {
    // Twelve turns of two answers: the answer 2t + a is the item 4t + 1 + a (his message is the item 4t).
    let (_guard, handle, _terminal, view) = chat_window(cx, true, chatty(12, 2, 4));
    size_to(cx, handle, 1280.0, 700.0);
    point_on_the_strip(cx, handle);
    let you = boxes(cx, handle);
    assert_eq!(you["history-rail-tab-active"], you["history-rail-tab-you"], "the panel opens on his own messages: {:?}", panel_names(&you));
    assert_eq!(you["history-rail-marked"], you["history-rail-row-11"], "the last of his twelve messages is the one that is marked at the end of the Thread");
    press_on(cx, handle, "history-rail-tab-agent");
    let agent = boxes(cx, handle);
    assert_eq!(agent["history-rail-tab-active"], agent["history-rail-tab-agent"], "the press took the second tab");
    assert_eq!(agent["history-rail-panel"], you["history-rail-panel"], "the panel is where it was and as tall: it is made for the longer of the two lists");
    assert_eq!(agent["history-rail-tab-agent"], you["history-rail-tab-agent"], "so the tab that was pressed is still under the pointer");
    assert_eq!(agent["history-rail-marked"], agent["history-rail-row-23"], "of the 24 answers the last is marked at the end of the Thread: {:?}", panel_names(&agent));
    // A press on the row of the answer 17 (the second answer of the ninth turn: the item 34) goes there.
    let row = agent.get("history-rail-row-17").copied().unwrap_or_else(|| panic!("the answer 17 is in sight: {:?}", panel_names(&agent)));
    cx.update_window(handle, |_, window, cx| press_at(window, cx, row.0 + row.2 / 2.0, row.1 + row.3 / 2.0)).unwrap();
    settle(cx, handle);
    settle(cx, handle);
    let at = cx.update_window(handle, |_, _, cx| row_under_top(&view, 34, cx)).unwrap();
    assert!(at.is_some_and(|top| (top - S4).abs() <= 2.0), "the Thread went to that answer (the item 34): {at:?}");
    let after = boxes(cx, handle);
    assert_eq!(after["history-rail-tab-active"], after["history-rail-tab-agent"], "the panel stays on the tab that was pressed");
    assert_eq!(after["history-rail-marked"], after["history-rail-row-17"], "and its row is the one that is marked now: {:?}", panel_names(&after));
}

#[gpui_kit::test]
fn the_panel_opens_on_his_own_messages_each_time_it_opens_whatever_tab_it_was_left_on(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, chatty(8, 2, 4));
    size_to(cx, handle, 1280.0, 700.0);
    point_on_the_strip(cx, handle);
    press_on(cx, handle, "history-rail-tab-agent");
    let agent = boxes(cx, handle);
    assert_eq!(agent["history-rail-tab-active"], agent["history-rail-tab-agent"]);
    cx.update_window(handle, |_, window, cx| move_to(window, cx, AWAY, 300.0)).unwrap();
    cx.executor().advance_clock(Duration::from_millis(400));
    settle(cx, handle);
    assert!(panel_names(&boxes(cx, handle)).is_empty(), "the pointer left and the panel went");
    point_on_the_strip(cx, handle);
    let again = boxes(cx, handle);
    assert_eq!(again["history-rail-tab-active"], again["history-rail-tab-you"], "it comes again on his own: {:?}", panel_names(&again));
}

#[gpui_kit::test]
fn a_thread_that_has_no_answers_has_a_greyed_agent_tab_and_a_press_on_it_takes_nothing(cx: &mut TestAppContext) {
    // Twelve messages of five lines and no answer to any of them.
    let said: Vec<Event> = (0..12)
        .map(|n| Event::User { text: format!("message {n}\nline two\nline three\nline four\nline five"), queued: false, files: Vec::new() })
        .collect();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    size_to(cx, handle, 1280.0, 700.0);
    let rest = boxes(cx, handle);
    assert!(rest.contains_key("history-rail"), "twelve messages of five lines do not fit on one screen: {:?}", rest.keys().collect::<Vec<_>>());
    point_on_the_strip(cx, handle);
    let before = boxes(cx, handle);
    assert!(before.contains_key("history-rail-tab-agent"), "the tab is there, greyed: {:?}", panel_names(&before));
    assert_eq!(before["history-rail-tab-active"], before["history-rail-tab-you"]);
    press_on(cx, handle, "history-rail-tab-agent");
    let after = boxes(cx, handle);
    assert_eq!(after["history-rail-tab-active"], after["history-rail-tab-you"], "a press on it takes nothing: {:?}", panel_names(&after));
    assert!(after.contains_key("history-rail-marked") && after.contains_key("history-rail-row-11"), "and the list is still his twelve messages: {:?}", panel_names(&after));
}

#[gpui_kit::test]
fn the_first_answer_of_a_thread_of_500_is_shown_after_a_press_on_its_row_in_the_agent_tab(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, turns(500, 1));
    size_to(cx, handle, 1280.0, 900.0);
    assert!(view.read_with(cx, |view, _| view.from) > 0, "a Thread of 1,500 items is built from its last rows on");
    point_on_the_strip(cx, handle);
    press_on(cx, handle, "history-rail-tab-agent");
    let panel = boxes(cx, handle)["history-rail-panel"];
    cx.update_window(handle, |_, window, cx| wheel_at(window, cx, panel.0 + panel.2 / 2.0, panel.1 + panel.3 / 2.0, 400_000.0)).unwrap();
    settle(cx, handle);
    let open = boxes(cx, handle);
    let row = open.get("history-rail-row-0").copied().unwrap_or_else(|| panic!("the first answer is in sight: {:?}", panel_names(&open)));
    cx.update_window(handle, |_, window, cx| press_at(window, cx, row.0 + row.2 / 2.0, row.1 + row.3 / 2.0)).unwrap();
    settle(cx, handle);
    settle(cx, handle);
    assert_eq!(view.read_with(cx, |view, _| view.from), 0, "the earlier rows were built first");
    let at = cx.update_window(handle, |_, _, cx| row_under_top(&view, 1, cx)).unwrap();
    assert!(at.is_some_and(|top| (top - S4).abs() <= 2.0), "and the first answer (the item 1) landed under the top of the list: {at:?}");
}

/// A key by the window's own input path, and the frames that follow it.
fn key(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| window.press(keys, cx)).unwrap();
    cx.run_until_parked();
    settle(cx, handle);
}

/// The stop of the Tab key that has the keyboard, by the name its key context gives it.
fn stop_of_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Option<String> {
    cx.update_window(handle, |_, window, _| crate::controls::stop_here(window)).unwrap()
}

/// The keyboard put in the field to write in, as it is when a Thread opens.
fn keyboard_in_the_field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
    })
    .unwrap();
    settle(cx, handle);
}

#[gpui_kit::test]
fn the_keys_alone_open_the_panel_move_go_and_give_the_focus_back(cx: &mut TestAppContext) {
    // Twelve turns of two answers: his message 9 is the item 36, and the answer 18 is the item 37.
    let (_guard, handle, _terminal, view) = chat_window(cx, true, chatty(12, 2, 4));
    size_to(cx, handle, 1280.0, 700.0);
    cx.update_window(handle, |_, window, cx| move_to(window, cx, AWAY, 300.0)).unwrap();
    keyboard_in_the_field(cx, handle, &view);
    assert!(panel_names(&boxes(cx, handle)).is_empty(), "no panel with the keyboard in the field and the pointer off the strip");
    // Shift-Tab goes back from the field to the stop before it, which is the strip: the panel opens for the keyboard as it does for the pointer.
    key(cx, handle, "shift-tab");
    assert_eq!(stop_of_the_keyboard(cx, handle).as_deref(), Some("history-rail"), "the keyboard is on the strip");
    let open = boxes(cx, handle);
    assert_eq!(open["history-rail-tab-active"], open["history-rail-tab-you"], "the panel is up on his own messages: {:?}", panel_names(&open));
    assert_eq!(open["history-rail-marked"], open["history-rail-row-11"], "with the row of the message that is read marked");
    // Up moves the marked row, and the Thread stays where it is until Enter.
    key(cx, handle, "up");
    key(cx, handle, "up");
    let moved = boxes(cx, handle);
    assert_eq!(moved["history-rail-marked"], moved["history-rail-row-9"], "two presses of Up: the marked row is two up: {:?}", panel_names(&moved));
    assert_eq!(moved["history-rail-active"], moved["history-rail-dash-11"], "the Thread has not moved: the dash that is read is the last");
    // Enter goes there.
    key(cx, handle, "enter");
    let at = cx.update_window(handle, |_, _, cx| row_under_top(&view, 36, cx)).unwrap();
    assert!(at.is_some_and(|top| (top - S4).abs() <= 2.0), "the Thread went to his message 9 (the item 36): {at:?}");
    let went = boxes(cx, handle);
    assert_eq!(went["history-rail-marked"], went["history-rail-row-9"], "its row stays marked, as it is the one that is read now");
    assert_eq!(went["history-rail-active"], went["history-rail-dash-9"], "and its dash is the one that is read");
    assert_eq!(stop_of_the_keyboard(cx, handle).as_deref(), Some("history-rail"), "the keyboard stays on the strip for the next move");
    // Right changes the tab; the marked row is the last answer that is at or above where he reads, the answer 17. Down and Enter go on.
    key(cx, handle, "right");
    let agent = boxes(cx, handle);
    assert_eq!(agent["history-rail-tab-active"], agent["history-rail-tab-agent"], "Right is the tab of the agent");
    assert_eq!(agent["history-rail-marked"], agent["history-rail-row-17"], "the answer 17 is the last above his message 9: {:?}", panel_names(&agent));
    key(cx, handle, "down");
    key(cx, handle, "enter");
    let at = cx.update_window(handle, |_, _, cx| row_under_top(&view, 37, cx)).unwrap();
    assert!(at.is_some_and(|top| (top - S4).abs() <= 2.0), "the Thread went to the answer 18 (the item 37): {at:?}");
    key(cx, handle, "left");
    let you = boxes(cx, handle);
    assert_eq!(you["history-rail-tab-active"], you["history-rail-tab-you"], "Left is his own again");
    // Escape shuts the panel and gives the keyboard back to the field.
    key(cx, handle, "escape");
    assert!(panel_names(&boxes(cx, handle)).is_empty(), "Escape closed the panel: {:?}", panel_names(&boxes(cx, handle)));
    assert_eq!(stop_of_the_keyboard(cx, handle), None, "the keyboard is not on a stop any more");
    assert!(cx.update_window(handle, |_, window, cx| view.read(cx).focus.is_focused(window)).unwrap(), "it is in the field to write in");
}

#[gpui_kit::test]
fn the_strip_that_goes_while_it_has_the_keyboard_gives_it_back_to_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, chatty(12, 2, 4));
    size_to(cx, handle, 1280.0, 700.0);
    cx.update_window(handle, |_, window, cx| move_to(window, cx, AWAY, 300.0)).unwrap();
    keyboard_in_the_field(cx, handle, &view);
    key(cx, handle, "shift-tab");
    assert_eq!(stop_of_the_keyboard(cx, handle).as_deref(), Some("history-rail"));
    // The pane is made too narrow for the strip with the keyboard on it. Mended for T3-1: 380, since the strip stays down to 400 now (it went at 800).
    size_to(cx, handle, 380.0, 700.0);
    settle(cx, handle);
    assert!(!boxes(cx, handle).contains_key("history-rail"), "the strip is gone at 380");
    assert!(cx.update_window(handle, |_, window, cx| view.read(cx).focus.is_focused(window)).unwrap(), "the keyboard went back to the field");
}
