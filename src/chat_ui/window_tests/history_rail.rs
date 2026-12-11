//! The strip at the side of a Thread, in a real window of GPUI's test context: where it stands, when it hides, where a press on it goes, how the
//! ticks grow under the pointer, and the one card that comes by the tick that is lit. The input is the window's own (`dispatch_event`), never a call of the view.

use super::jump_glide::let_the_jump_end;
use super::*;
use crate::chat_ui::history_rail::{CARD_MAX, CARD_W, FRAME, INSET, MARGIN_LEAST, PEAK, REST, THICK, frame_height};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

type Boxes = BTreeMap<String, (f32, f32, f32, f32)>;

/// Where the pointer is parked to be off the strip and off its card, which stands over the first 350 points of the pane: in the words of a window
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

/// How many ticks the strip draws (`history-tick-lit` is a second name of one of them, and is not counted).
fn dashes_in(boxes: &Boxes) -> usize {
    boxes.keys().filter(|name| name.strip_prefix("history-tick-").is_some_and(|rest| rest.parse::<usize>().is_ok())).count()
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
fn the_strip_has_a_tick_for_each_message_of_the_person_in_a_frame_at_the_pane_edge_and_not_for_more(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(6, 5));
    size_to(cx, handle, 1280.0, 700.0);
    let drawn = boxes(cx, handle);
    assert!(drawn.contains_key("history-rail"), "the strip is there: {:?}", drawn.keys().collect::<Vec<_>>());
    assert_eq!(dashes_in(&drawn), 6, "one tick for each message of his: {:?}", drawn.keys().collect::<Vec<_>>());
    let frame = drawn["history-rail"];
    assert_eq!(frame.2, FRAME, "the frame is {FRAME} points wide: {frame:?}");
    assert!(frame.2 >= crate::controls::HIT && frame.3 >= crate::controls::HIT, "and a thumb finds {} points each way: {frame:?}", crate::controls::HIT);
    assert!((frame.0 - INSET).abs() <= 0.5, "it begins {INSET} points from the pane's left edge: {frame:?}");
    // Each tick is inside the frame, one under the other, and the last one is the one that is read while the Thread is at its end.
    for k in 0..6 {
        let dash = drawn[&format!("history-tick-{k}")];
        assert!(dash.0 >= frame.0 && dash.0 + dash.2 <= frame.0 + frame.2 && dash.1 >= frame.1 && dash.1 + dash.3 <= frame.1 + frame.3, "tick {k} is in the frame: {dash:?} in {frame:?}");
        if k > 0 {
            assert!(dash.1 > drawn[&format!("history-tick-{}", k - 1)].1, "the ticks go down in the order of the messages");
        }
    }
    assert_eq!(drawn["history-rail-active"], drawn["history-tick-5"], "at the end of the Thread the last message is the one that is read");
    // Mended for build167: the tick that is read is no longer than the others (they are all 6 long at rest, Cursor's); it is the plain text and they are quiet.
    assert_eq!(drawn["history-rail-active"].2, drawn["history-tick-4"].2, "the one that is read is as long as the others at rest");
}

#[gpui_kit::test]
fn a_press_on_the_strip_goes_to_the_nearest_of_his_messages(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, turns(12, 6));
    size_to(cx, handle, 1280.0, 700.0);
    let drawn = boxes(cx, handle);
    assert_eq!(dashes_in(&drawn), 12);
    let (x, y4) = {
        let dash = drawn["history-tick-4"];
        (dash.0 + dash.2 / 2.0, dash.1 + dash.3 / 2.0)
    };
    // A press a little under the middle of the fifth tick is still nearest to it, and not to the sixth.
    // The jump that a press takes glides (`build309`, his A900c): the clock goes on until it is over, and the list is where the cut put it.
    cx.update_window(handle, |_, window, cx| press_at(window, cx, x, y4 + 3.0)).unwrap();
    let_the_jump_end(cx, handle);
    let at = cx.update_window(handle, |_, _, cx| row_under_top(&view, 12, cx)).unwrap();
    let at = at.expect("his fifth message (the item 12) is drawn: the Thread went to it");
    assert!((at - S4).abs() <= 2.0, "it lands where a row lands under the top of the list, {S4} points: {at}");
    let after = boxes(cx, handle);
    assert_eq!(after["history-rail-active"], after["history-tick-4"], "and it is the one that is read now");
    // Between two ticks the nearer wins: a little under the middle of the eighth and the ninth, which is nearer to the ninth.
    let (y7, y8) = {
        let (seventh, eighth) = (after["history-tick-7"], after["history-tick-8"]);
        (seventh.1 + seventh.3 / 2.0, eighth.1 + eighth.3 / 2.0)
    };
    cx.update_window(handle, |_, window, cx| press_at(window, cx, x, (y7 + y8) / 2.0 + 1.0)).unwrap();
    let_the_jump_end(cx, handle);
    let (eighth, ninth) = cx.update_window(handle, |_, _, cx| (row_under_top(&view, 21, cx), row_under_top(&view, 24, cx))).unwrap();
    assert!(ninth.is_some_and(|top| (top - S4).abs() <= 2.0), "a press nearer to the ninth tick goes to the ninth message (the item 24): {eighth:?} {ninth:?}");
}

// Mended to the new rule (his direction of 2026-12-02, b4725, on Cursor's rail; rule 8): the strip is not drawn where the margin beside the column is under `MARGIN_LEAST`, which is a pane of
// 884 points with the column at its width of 780 (it was: a pane under 400, T3-1 of the third audit, and the column gave up room at its left from the first message). Where the strip is
// drawn is `strip_narrow`.
#[gpui_kit::test]
fn the_strip_is_not_drawn_where_the_margin_beside_the_column_is_under_the_least(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(6, 5));
    let least = COLUMN + 2.0 * MARGIN_LEAST;
    size_to(cx, handle, least - 1.0, 700.0);
    let narrow = boxes(cx, handle);
    assert!(!narrow.contains_key("history-rail") && dashes_in(&narrow) == 0, "a point under the least there is no strip: {:?}", narrow.keys().filter(|name| name.starts_with("history")).collect::<Vec<_>>());
    size_to(cx, handle, least, 700.0);
    let exact = boxes(cx, handle);
    assert!(exact.contains_key("history-rail"), "at the least there is: {:?}", exact.keys().collect::<Vec<_>>());
    size_to(cx, handle, 400.0, 700.0);
    assert!(!boxes(cx, handle).contains_key("history-rail"), "at 400, which the old rule gave a strip, there is none");
    size_to(cx, handle, 320.0, 700.0);
    assert!(!boxes(cx, handle).contains_key("history-rail"), "at 320, the least a pane can be, there is none");
}

#[gpui_kit::test]
fn a_thread_of_one_message_has_no_strip_and_the_second_message_makes_one_of_two_ticks(cx: &mut TestAppContext) {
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
    // The Thread is at its end, so the second is the one that is read. (It was the longer of the two, so that two dashes of one length did not read as an
    // equals sign; the ticks are all of a length at rest now and the one that is read is the plain one, build167.)
    assert_eq!(two["history-rail-active"], two["history-tick-1"], "the second is read at the end of the Thread");
    assert_eq!(two["history-tick-1"].2, two["history-tick-0"].2, "and it is as long as the first: {:?}", two);
}

#[gpui_kit::test]
fn a_press_on_either_tick_of_two_goes_to_its_message_and_the_mark_follows_it(cx: &mut TestAppContext) {
    // Two messages with answers that do not fit one screen, the second tall enough for its row to be brought to the top: the strip is there,
    // and each dash is a place to go to.
    let (_guard, handle, _terminal, view) = chat_window(cx, true, turns(2, 40));
    size_to(cx, handle, 1280.0, 700.0);
    let drawn = boxes(cx, handle);
    assert_eq!(dashes_in(&drawn), 2, "{:?}", drawn.keys().collect::<Vec<_>>());
    let centre = |dash: (f32, f32, f32, f32)| (dash.0 + dash.2 / 2.0, dash.1 + dash.3 / 2.0);
    let (x, y0) = centre(drawn["history-tick-0"]);
    cx.update_window(handle, |_, window, cx| press_at(window, cx, x, y0)).unwrap();
    let_the_jump_end(cx, handle);
    let first = cx.update_window(handle, |_, _, cx| row_under_top(&view, 0, cx)).unwrap();
    assert!(first.is_some_and(|top| (top - S4).abs() <= 2.0), "a press on the first tick goes to his first message (the item 0): {first:?}");
    let after = boxes(cx, handle);
    assert_eq!(after["history-rail-active"], after["history-tick-0"], "and the first is the one that is read now");
    let (x, y1) = centre(after["history-tick-1"]);
    cx.update_window(handle, |_, window, cx| press_at(window, cx, x, y1)).unwrap();
    let_the_jump_end(cx, handle);
    let second = cx.update_window(handle, |_, _, cx| row_under_top(&view, 3, cx)).unwrap();
    assert!(second.is_some_and(|top| (top - S4).abs() <= 2.0), "a press on the second goes to his second message (the item 3): {second:?}");
    let last = boxes(cx, handle);
    assert_eq!(last["history-rail-active"], last["history-tick-1"], "and the second is the one that is read now");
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
fn a_queued_message_is_not_a_tick(cx: &mut TestAppContext) {
    let mut said = turns(3, 8);
    said.push(Event::Working { doing: Some("thinking".into()), secs: 0 });
    said.push(Event::User { text: "and then this".into(), queued: true, files: Vec::new() });
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    size_to(cx, handle, 1280.0, 700.0);
    assert_eq!(dashes_in(&boxes(cx, handle)), 3, "the message that waits has no row yet, and no tick");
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

// ---- the card ----------------------------------------------------------------------------------------------------------------------

/// The window drawn for what glides and arrives to be done: the lengths of the ticks take 100 ms and the card comes in 100.
fn glide(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    settle(cx, handle);
    crate::widgets::advance_clock(Duration::from_millis(250));
    settle(cx, handle);
}

/// The pointer comes onto the middle of the frame, and the window settles.
fn point_on_the_strip(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let frame = boxes(cx, handle)["history-rail"];
    cx.update_window(handle, |_, window, cx| move_to(window, cx, frame.0 + frame.2 / 2.0, frame.1 + frame.3 / 2.0)).unwrap();
    glide(cx, handle);
}

/// The pointer comes onto the tick `k`, a point above the middle of it (`up`) or a point under, and the window settles for what glides to be done.
fn point_on_tick(cx: &mut TestAppContext, handle: AnyWindowHandle, k: usize, up: bool) {
    let tick = boxes(cx, handle)[&format!("history-tick-{k}")];
    let (x, y) = (tick.0 + 2.0, tick.1 + tick.3 / 2.0 + if up { -1.0 } else { 1.0 });
    cx.update_window(handle, |_, window, cx| move_to(window, cx, x, y)).unwrap();
    glide(cx, handle);
}

/// How long each of the ticks `from..to` was drawn in the frame that `boxes` drew last, to the half point: the text that `boxes` reads is rounded to whole
/// points (and to the even one at a half), and the lengths of the ticks go by halves (6.5, 13.5), so they are read as the frame drew them.
fn lengths_of(from: usize, to: usize) -> Vec<f32> {
    (from..to).map(|k| crate::probe::drawn_of(&format!("history-tick-{k}")).unwrap_or_else(|| panic!("tick {k} was not drawn")).2).collect()
}

/// A turn of the wheel over a point of the window: `up` points towards the start of what is under it (a trackpad's finger going down).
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

#[gpui_kit::test]
fn a_pointer_on_a_tick_lights_it_grows_its_neighbours_as_cursors_were_measured_and_brings_one_card(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(12, 6));
    size_to(cx, handle, 1280.0, 700.0);
    let rest = boxes(cx, handle);
    assert!(!rest.contains_key("history-card") && !rest.contains_key("history-tick-lit"), "nothing is lit and there is no card at rest: {:?}", rest.keys().filter(|name| name.starts_with("history")).collect::<Vec<_>>());
    assert_eq!(lengths_of(0, 12), vec![REST; 12], "every tick is {REST} long at rest");
    assert!((0..12).all(|k| rest[&format!("history-tick-{k}")].3 == THICK), "and {THICK} thick");
    assert_eq!(rest["history-rail"].3, frame_height(12));
    // The pointer comes onto the sixth, a little above its middle: the table of the owner's picture, tick by tick.
    point_on_tick(cx, handle, 5, true);
    let lit = boxes(cx, handle);
    assert_eq!(lengths_of(0, 12), vec![6.0, 6.5, 8.5, 10.5, 15.0, 19.0, 13.5, 9.5, 7.5, 6.0, 6.0, 6.0], "{:?}", lit.keys().filter(|name| name.starts_with("history-tick")).collect::<Vec<_>>());
    assert_eq!(lit["history-tick-lit"], lit["history-tick-5"], "the one that is lit is the sixth");
    let (frame, tick, card) = (lit["history-rail"], lit["history-tick-5"], *lit.get("history-card").expect("one card"));
    assert!(tick.0 >= frame.0 && tick.0 + tick.2 <= frame.0 + frame.2, "the longest tick is inside the frame: {tick:?} in {frame:?}");
    assert_eq!(card.2, CARD_W, "the card is {CARD_W} wide: {card:?}");
    assert!((card.0 - (frame.0 + frame.2 + 8.0)).abs() <= 0.5, "8 points to the right of the frame: {card:?} {frame:?}");
    assert!((card.1 - (tick.1 + tick.3 / 2.0 - 5.0)).abs() <= 0.5, "its top edge 5 points above the middle of the tick, so that it hangs from it: {card:?} {tick:?}");
    assert!(card.3 >= 28.0 && card.3 <= CARD_MAX + 0.5, "one to two lines of each of the two parts: {card:?}");
    // The lower half of the same tick: the same bump the other way up (the ticks under it are the ones that grow more).
    point_on_tick(cx, handle, 5, false);
    let lower = boxes(cx, handle);
    let exact = lengths_of(0, 12);
    assert_eq!((exact[4], exact[6]), (13.5, 15.0), "the pointer is under the middle: the ticks below it are the near ones");
    assert_eq!(lower["history-tick-lit"], lower["history-tick-5"]);
    // Another tick: the card goes with it and hangs from that one.
    point_on_tick(cx, handle, 9, true);
    let moved = boxes(cx, handle);
    assert_eq!(moved["history-tick-lit"], moved["history-tick-9"]);
    assert_eq!(moved["history-tick-9"].2, PEAK);
    assert_eq!(moved["history-tick-5"].2, REST, "and the sixth is at rest again");
    let (tick, card) = (moved["history-tick-9"], moved["history-card"]);
    assert!((card.1 - (tick.1 + tick.3 / 2.0 - 5.0)).abs() <= 0.5, "the card hangs from the tick that is lit now: {card:?} {tick:?}");
    // The pointer leaves: the card is gone in the frame that it leaves, and the ticks are at rest again after they have glided back.
    cx.update_window(handle, |_, window, cx| move_to(window, cx, AWAY, 300.0)).unwrap();
    settle(cx, handle);
    let gone = boxes(cx, handle);
    assert!(!gone.contains_key("history-card") && !gone.contains_key("history-tick-lit"), "no card and nothing lit: {:?}", gone.keys().filter(|name| name.starts_with("history")).collect::<Vec<_>>());
    glide(cx, handle);
    boxes(cx, handle);
    assert_eq!(lengths_of(0, 12), vec![REST; 12], "every tick is at rest again");
}

#[gpui_kit::test]
fn the_ticks_glide_to_their_lengths_in_a_hundred_milliseconds_where_motion_is_wanted(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(12, 6));
    // The clock is the test's own: it moves by `advance_clock` and never by the time that the frames take on a loaded machine (a glide read at its
    // half had run to its end before the read, once, with the whole group of rail tests beside it).
    let _clock = crate::widgets::step_clock_in_test();
    size_to(cx, handle, 1280.0, 700.0);
    let tick = boxes(cx, handle)["history-tick-5"];
    cx.update_window(handle, |_, window, cx| move_to(window, cx, tick.0 + 2.0, tick.1 + tick.3 / 2.0 - 1.0)).unwrap();
    settle(cx, handle);
    let begun = boxes(cx, handle)["history-tick-5"].2;
    assert_eq!(begun, REST, "the pointer has only just come, and on the test's own clock no time has gone: the tick has not grown yet");
    crate::widgets::advance_clock(Duration::from_millis(50));
    settle(cx, handle);
    let half = boxes(cx, handle)["history-tick-5"].2;
    assert!(half > begun && half < PEAK, "half the time on, it is on its way: {begun} then {half}");
    crate::widgets::advance_clock(Duration::from_millis(100));
    settle(cx, handle);
    assert_eq!(boxes(cx, handle)["history-tick-5"].2, PEAK, "after 100 ms it is as long as it is to be");
}

#[gpui_kit::test]
fn where_no_motion_is_wanted_the_ticks_are_their_length_at_once_and_the_card_is_there_and_goes_in_the_frame(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(8, 6));
    size_to(cx, handle, 1280.0, 800.0);
    cx.update(|cx| {
        cx.set_reduce_motion(true);
        crate::widgets::follow_the_system(cx);
    });
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let tick = boxes(cx, handle)["history-tick-3"];
        cx.update_window(handle, |_, window, cx| move_to(window, cx, tick.0 + 2.0, tick.1 + tick.3 / 2.0 - 1.0)).unwrap();
        settle(cx, handle);
        let open = boxes(cx, handle);
        assert_eq!(open["history-tick-3"].2, PEAK, "with no motion the tick is nineteen long in the frame that the pointer came");
        assert!(open.contains_key("history-card"));
        cx.update_window(handle, |_, window, cx| move_to(window, cx, AWAY, 300.0)).unwrap();
        settle(cx, handle);
        let after = boxes(cx, handle);
        assert!(!after.contains_key("history-card"), "with no motion the card is gone at once");
        assert_eq!(after["history-tick-3"].2, REST, "and the tick is at rest at once");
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
fn a_long_message_and_a_long_answer_are_cut_to_two_lines_each_and_the_card_is_never_taller_than_80(cx: &mut TestAppContext) {
    let long = "word ".repeat(120);
    let mut said = vec![
        Event::User { text: long.clone(), queued: false, files: Vec::new() },
        Event::Said { text: format!("{long}\n\nand a second paragraph"), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    said.extend(turns(7, 6));
    // The last message, with no answer yet: the card is his words alone.
    said.push(Event::User { text: "and the last one".into(), queued: false, files: Vec::new() });
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    size_to(cx, handle, 1280.0, 700.0);
    point_on_tick(cx, handle, 0, true);
    let long_card = boxes(cx, handle)["history-card"];
    assert_eq!(long_card.3, CARD_MAX, "two lines of his words, four points, two lines of the answer, and the room above and below: {long_card:?}");
    assert_eq!(long_card.2, CARD_W);
    point_on_tick(cx, handle, 8, true);
    let alone = boxes(cx, handle)["history-card"];
    assert!((alone.3 - (16.0 + 2.0 * 6.0)).abs() <= 0.5, "a message that has no answer yet is one line of his words and no more: {alone:?}");
    point_on_tick(cx, handle, 3, true);
    let short = boxes(cx, handle)["history-card"];
    assert!(short.3 > alone.3 && short.3 < CARD_MAX + 0.5, "a short message with an answer of a line or two stands between: {short:?}");
    // The card is inside the room that the Thread has, at either end of the strip.
    let room = boxes(cx, handle)["chat-transcript"];
    for k in [0, 8] {
        point_on_tick(cx, handle, k, true);
        let card = boxes(cx, handle)["history-card"];
        assert!(card.1 >= room.1 && card.1 + card.3 <= room.1 + room.3 + 0.5, "the card of tick {k} is inside the room: {card:?} {room:?}");
    }
}

#[gpui_kit::test]
fn the_tick_that_is_read_follows_the_wheel(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(12, 6));
    size_to(cx, handle, 1280.0, 700.0);
    assert_eq!(boxes(cx, handle)["history-rail-active"], boxes(cx, handle)["history-tick-11"], "at the end it is the last");
    cx.update_window(handle, |_, window, cx| wheel_at(window, cx, 600.0, 300.0, 1400.0)).unwrap();
    settle(cx, handle);
    let after = boxes(cx, handle);
    assert!(after.contains_key("history-rail-active"), "the strip is still there");
    let read = (0..12).find(|k| after[&format!("history-tick-{k}")] == after["history-rail-active"]).expect("one of them is the one that is read");
    assert!(read < 11, "about a turn and a half up the one that is read is an earlier one: {read}");
}

#[gpui_kit::test]
fn a_thread_of_500_has_31_ticks_for_its_last_31_messages_and_a_card_for_each(cx: &mut TestAppContext) {
    // Mended: the 31 ticks were a sample of all 500 messages, the first and the last among them; they are one tick for each of the last 31 now (the window of the strip goes along the
    // messages, `history_window.rs`), so the first message has no tick until the window is taken there.
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(500, 1));
    size_to(cx, handle, 1280.0, 900.0);
    let rest = boxes(cx, handle);
    assert_eq!(dashes_in(&rest), 31, "Cursor's 31, of the 500 messages");
    assert!(rest.contains_key("history-tick-469") && rest.contains_key("history-tick-499"), "the ticks are the messages 469 to 499");
    assert!(!rest.contains_key("history-tick-468") && !rest.contains_key("history-tick-0"), "and no sample of the others");
    assert_eq!(rest["history-rail"].3, frame_height(31));
    assert_eq!(rest["history-rail-active"], rest["history-tick-499"], "at the end the last is the one that is read");
    // The pointer on the first tick and on the last: a card by each, inside the room.
    let room = rest["chat-transcript"];
    for k in [469, 499] {
        let tick = boxes(cx, handle)[&format!("history-tick-{k}")];
        cx.update_window(handle, |_, window, cx| move_to(window, cx, tick.0 + 2.0, tick.1 + tick.3 / 2.0)).unwrap();
        glide(cx, handle);
        let open = boxes(cx, handle);
        let card = *open.get("history-card").unwrap_or_else(|| panic!("a card by the tick {k}"));
        assert!(card.1 >= room.1 && card.1 + card.3 <= room.1 + room.3 + 0.5, "the card of {k} is inside the room: {card:?} {room:?}");
        assert_eq!(open["history-tick-lit"], open[&format!("history-tick-{k}")]);
    }
}

#[gpui_kit::test]
fn an_answer_that_grows_is_no_tick_and_a_new_message_has_one_that_is_read(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, turns(12, 6));
    size_to(cx, handle, 1280.0, 700.0);
    let tick = boxes(cx, handle)["history-tick-3"];
    cx.update_window(handle, |_, window, cx| press_at(window, cx, tick.0 + 2.0, tick.1 + tick.3 / 2.0)).unwrap();
    let_the_jump_end(cx, handle);
    let up = boxes(cx, handle);
    assert_eq!(up["history-rail-active"], up["history-tick-3"], "the press put the mark at his fourth message");
    assert!(up.contains_key("history-card"), "the pointer is still on the strip: the card is up");
    // An answer grows at the end of the Thread, far under where he reads: the strip is as it was.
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
    assert_eq!(dashes_in(&grown), 12, "an answer is no tick");
    assert_eq!(grown["history-rail-active"], grown["history-tick-3"], "and the tick that was marked is marked still");
    // A new message of his takes the Thread to its end: it has a tick and the tick is the one that is read.
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&turns(1, 6), cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
    settle(cx, handle);
    let after = boxes(cx, handle);
    assert_eq!(dashes_in(&after), 13);
    assert_eq!(after["history-rail-active"], after["history-tick-12"], "the new message is the one that is read");
}

#[gpui_kit::test]
fn a_thread_that_is_cleared_while_the_card_is_up_takes_the_strip_and_the_card_with_it_and_a_new_one_starts_shut(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, turns(8, 6));
    size_to(cx, handle, 1280.0, 700.0);
    point_on_the_strip(cx, handle);
    assert!(boxes(cx, handle).contains_key("history-card"));
    let mut again = vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s2".into()) }];
    again.extend(turns(1, 12));
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&again, cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
    settle(cx, handle);
    let cleared = boxes(cx, handle);
    assert!(!cleared.contains_key("history-rail") && !cleared.contains_key("history-card") && dashes_in(&cleared) == 0, "a message alone is no strip, and no card");
    // A second comes, the pointer having gone to the text: the strip is back and the card is not up.
    cx.update_window(handle, |_, window, cx| move_to(window, cx, AWAY, 300.0)).unwrap();
    settle(cx, handle);
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&turns(1, 12), cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
    settle(cx, handle);
    let back = boxes(cx, handle);
    assert!(back.contains_key("history-rail") && !back.contains_key("history-card"), "the strip is back and the card is not up");
}

// Mended for T3-1: the strip is gone under 400 points, so the pane is made 380 wide.
#[gpui_kit::test]
fn a_pane_that_is_made_narrower_than_400_while_the_card_is_up_takes_it_away_and_it_stays_shut_when_the_pane_is_wide_again(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(8, 6));
    size_to(cx, handle, 1280.0, 800.0);
    point_on_the_strip(cx, handle);
    assert!(boxes(cx, handle).contains_key("history-card"));
    size_to(cx, handle, 380.0, 800.0);
    let narrow = boxes(cx, handle);
    assert!(!narrow.contains_key("history-rail") && !narrow.contains_key("history-card"), "nothing at 380");
    size_to(cx, handle, 1280.0, 800.0);
    let wide = boxes(cx, handle);
    assert!(wide.contains_key("history-rail") && !wide.contains_key("history-card"), "wide again, the strip is there and the card is not (the pointer is not on it)");
}

#[gpui_kit::test]
fn a_move_of_the_pointer_over_the_strip_asks_for_a_frame_only_when_it_lights_another_tick_or_the_other_half_of_one(cx: &mut TestAppContext) {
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
    // The tick is in the fourth cell: 6 points above the first and 10 for each; the pointer comes onto its upper half.
    let at = |cell: f32| frame.1 + 6.0 + cell * 10.0;
    cx.update_window(handle, |_, window, cx| {
        move_to(window, cx, frame.0 + 6.0, at(3.2));
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(rail.get() >= 1, "the pointer coming onto the strip lights a tick: a frame");
    // What glides to its length is done before what is asked for is counted: a frame that is asked for while the ticks glide is no move's.
    glide(cx, handle);
    thread.set(0);
    rail.set(0);
    // It moves about in the same half of the same tick: nothing that is drawn changes, so nothing is asked for.
    cx.update_window(handle, |_, window, cx| {
        for step in 0..12 {
            move_to(window, cx, frame.0 + 3.0 + (step % 5) as f32 * 4.0, at(3.1 + (step % 3) as f32 * 0.1));
        }
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(rail.get(), 0, "12 moves inside the half of one tick ask the strip for no frame: it was told {} times", rail.get());
    // The lower half of the same tick, and then the next tick: a frame each.
    cx.update_window(handle, |_, window, cx| move_to(window, cx, frame.0 + 6.0, at(3.8))).unwrap();
    cx.run_until_parked();
    assert!(rail.get() >= 1, "the other half of the tick is a change: a frame");
    glide(cx, handle);
    rail.set(0);
    cx.update_window(handle, |_, window, cx| move_to(window, cx, frame.0 + 6.0, at(4.2))).unwrap();
    cx.run_until_parked();
    assert!(rail.get() >= 1, "the next tick is another");
    assert_eq!(thread.get(), 0, "and the Thread is never drawn for it: it was told {} times", thread.get());
    // And it leaves: one more change.
    rail.set(0);
    cx.update_window(handle, |_, window, cx| {
        move_to(window, cx, frame.0 - 200.0, frame.1 + 8.0);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(rail.get() >= 1, "the pointer leaving it asks for a frame");
    drop(subscriptions);
}

#[gpui_kit::test]
fn escape_shuts_the_card_that_the_pointer_brought_and_it_comes_again_when_the_pointer_has_been_away(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, turns(8, 6));
    size_to(cx, handle, 1280.0, 800.0);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.focus.focus(window, cx))).unwrap();
    point_on_the_strip(cx, handle);
    assert!(boxes(cx, handle).contains_key("history-card"));
    cx.update_window(handle, |_, window, cx| window.press("escape", cx)).unwrap();
    settle(cx, handle);
    let shut = boxes(cx, handle);
    assert!(!shut.contains_key("history-card") && !shut.contains_key("history-tick-lit"), "Escape shuts it");
    // The pointer moves about on the strip: it stays shut.
    let frame = shut["history-rail"];
    cx.update_window(handle, |_, window, cx| move_to(window, cx, frame.0 + 6.0, frame.1 + 12.0)).unwrap();
    settle(cx, handle);
    assert!(!boxes(cx, handle).contains_key("history-card"), "and it stays shut while the pointer is on the strip");
    // It leaves and comes back: the card is up again.
    cx.update_window(handle, |_, window, cx| move_to(window, cx, AWAY, 300.0)).unwrap();
    settle(cx, handle);
    point_on_the_strip(cx, handle);
    assert!(boxes(cx, handle).contains_key("history-card"), "the pointer came back: the card is up again");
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
fn the_keys_alone_bring_the_card_move_the_lit_tick_go_and_give_the_focus_back(cx: &mut TestAppContext) {
    // Twelve turns of two answers: his message 9 is the item 36.
    let (_guard, handle, _terminal, view) = chat_window(cx, true, chatty(12, 2, 4));
    size_to(cx, handle, 1280.0, 700.0);
    cx.update_window(handle, |_, window, cx| move_to(window, cx, AWAY, 300.0)).unwrap();
    keyboard_in_the_field(cx, handle, &view);
    assert!(!boxes(cx, handle).contains_key("history-card"), "no card with the keyboard in the field and the pointer off the strip");
    // Shift-Tab goes back from the field to the stop before it, which is the strip: the card is up for the keyboard as it is for the pointer.
    key(cx, handle, "shift-tab");
    assert_eq!(stop_of_the_keyboard(cx, handle).as_deref(), Some("history-rail"), "the keyboard is on the strip");
    let open = boxes(cx, handle);
    assert!(open.contains_key("history-card"), "the card is up for the keyboard: {:?}", open.keys().filter(|name| name.starts_with("history")).collect::<Vec<_>>());
    assert_eq!(open["history-tick-lit"], open["history-tick-11"], "on the message that is read, which is the last");
    // Up moves the lit tick, and the Thread stays where it is until Enter.
    key(cx, handle, "up");
    key(cx, handle, "up");
    let moved = boxes(cx, handle);
    assert_eq!(moved["history-tick-lit"], moved["history-tick-9"], "two presses of Up: the lit tick is two up");
    assert_eq!(moved["history-rail-active"], moved["history-tick-11"], "the Thread has not moved: the tick that is read is the last");
    let (tick, card) = (moved["history-tick-9"], moved["history-card"]);
    assert!((card.1 - (tick.1 + tick.3 / 2.0 - 5.0)).abs() <= 0.5, "the card went with it and hangs from the tick that is lit: {card:?} {tick:?}");
    // Enter goes there.
    key(cx, handle, "enter");
    let_the_jump_end(cx, handle);
    let at = cx.update_window(handle, |_, _, cx| row_under_top(&view, 36, cx)).unwrap();
    assert!(at.is_some_and(|top| (top - S4).abs() <= 2.0), "the Thread went to his message 9 (the item 36): {at:?}");
    let went = boxes(cx, handle);
    assert_eq!(went["history-tick-lit"], went["history-tick-9"], "its tick stays lit, as it is the one that is read now");
    assert_eq!(went["history-rail-active"], went["history-tick-9"], "and it is the one that is read");
    assert_eq!(stop_of_the_keyboard(cx, handle).as_deref(), Some("history-rail"), "the keyboard stays on the strip for the next move");
    // Home and End go to the ends, round the stack as every list of the window does.
    // Each is read in ONE frame: two frames in a row are two points of a glide, and the lengths of the ticks differ between them.
    key(cx, handle, "home");
    let first = boxes(cx, handle);
    assert_eq!(first["history-tick-lit"], first["history-tick-0"], "Home is the first message");
    key(cx, handle, "end");
    let last = boxes(cx, handle);
    assert_eq!(last["history-tick-lit"], last["history-tick-11"], "End is the last");
    // Left and Right are no keys of the strip now (it has no tabs): they go on to whatever has them.
    key(cx, handle, "right");
    let still = boxes(cx, handle);
    assert_eq!(still["history-tick-lit"], still["history-tick-11"], "Right moves nothing");
    // Escape shuts the card and gives the keyboard back to the field.
    key(cx, handle, "escape");
    assert!(!boxes(cx, handle).contains_key("history-card"), "Escape took the card away");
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
