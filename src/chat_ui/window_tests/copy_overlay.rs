//! The copy line under an older answer (`fix8_copy_overlay`): it stands where the line of the last answer stands in flow, wholly under the
//! answer's bottom edge, and keeps no room of its own, so the next row stands 28 points from the answer (the line and 4 points of air) where
//! it stood 38; it is lit by the pointer being on the answer or on the line itself, and no row moves when it shows. The last answer of a turn
//! that is over keeps what it had of room: the line in the room under it, at the same place when a row comes after it; the pointer lights it too, as it lights every
//! line, where it stood in the open before (his A933g).
//! The rule that says which answer is which is `list_slots::row_after_answer` (`tests/strip_over.rs`).

use super::*;
use crate::chat::{Event, How};
use std::collections::BTreeMap;

type Boxes = BTreeMap<String, (f32, f32, f32, f32)>;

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

fn move_to(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32) {
    cx.update_window(handle, |_, window, cx| {
        let event = gpui_kit::MouseMoveEvent { position: gpui_kit::point(px(x), px(y)), pressed_button: None, modifiers: gpui_kit::Modifiers::none() };
        window.dispatch_event(gpui_kit::PlatformInput::MouseMove(event), cx);
    })
    .unwrap();
    settle(cx, handle);
}

fn press_at(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32) {
    move_to(cx, handle, x, y);
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(px(x), px(y));
        let down = gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false };
        window.dispatch_event(gpui_kit::PlatformInput::MouseDown(down), cx);
        let up = gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 };
        window.dispatch_event(gpui_kit::PlatformInput::MouseUp(up), cx);
    })
    .unwrap();
    settle(cx, handle);
}

fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

fn said(text: &str) -> Event {
    Event::Said { text: text.into(), fresh: true }
}

fn end() -> Event {
    Event::Done { how: How::Fine, words: "done".into(), secs: 2 }
}

/// An answer of a few lines, so that its last line is well inside its box.
fn answer(name: &str) -> String {
    format!("The {name} answer begins here.\n\nIt goes on for a second paragraph, which is the last line of it.")
}

/// 0 the user, 1 the older answer, 2 its end (no height), 3 the user, 4 the last answer, 5 its end.
fn two_turns() -> Vec<Event> {
    vec![user("first"), said(&answer("older")), end(), user("second"), said(&answer("last")), end()]
}

fn at(found: &Boxes, name: &str) -> (f32, f32, f32, f32) {
    found.get(name).copied().unwrap_or_else(|| panic!("{name} is not drawn: {:?}", found.keys().collect::<Vec<_>>()))
}

fn bottom(one: (f32, f32, f32, f32)) -> f32 {
    one.1 + one.3
}

#[gpui_kit::test]
fn the_copy_line_of_an_older_answer_stands_under_its_bottom_edge_and_the_next_row_stands_28_points_from_the_answer(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, two_turns());
    size_to(cx, handle, 860.0, 760.0);
    let found = boxes(cx, handle);
    let (older, strip, copy, next) = (at(&found, "chat-said-1"), at(&found, "msg-strip-1"), at(&found, "msg-copy-1"), at(&found, "msg-box-3"));
    // The line is the size it was, and a button of it is as big as a button is.
    assert!((strip.3 - STRIP).abs() <= 1.0, "the line keeps its height: {strip:?}");
    assert!(copy.2 >= STRIP - 1.0 && copy.3 >= STRIP - 1.0, "the copy button keeps its size: {copy:?}");
    // It stands where the line of the last answer stands in flow: its top at the answer's edge, all of it under the answer, so that the
    // icon in the middle of it is 6 points from the answer's lowest letters (the least that the pictures were asked for is 4).
    assert!((strip.1 - bottom(older)).abs() <= 1.0, "the line begins at the answer's bottom edge: {strip:?} under {older:?}");
    assert!((bottom(strip) - (bottom(older) + STRIP_HANG)).abs() <= 1.0, "the line ends {STRIP_HANG} points under the answer: {strip:?} under {older:?}");
    assert!(copy.1 >= strip.1 - 0.5 && bottom(copy) <= bottom(strip) + 0.5, "the button is inside the line: {copy:?} in {strip:?}");
    // It has no room of its own: the next row stands where the room that the line needs puts it, and 4 points of air are between.
    let gap = next.1 - bottom(older);
    assert!((gap - STRIP_GAP).abs() <= 1.0, "the next row is {STRIP_GAP} points under the answer, got {gap}");
    assert!(bottom(strip) + STRIP_AIR <= next.1 + 1.0, "the line does not reach the row after the answer, and leaves its air: {strip:?} over {next:?}");
}

fn kept(turn: u32) -> Event {
    Event::Checkpoint { turn, scope: "s".into(), root: "/w".into(), files: 0 }
}

#[gpui_kit::test]
fn a_thread_that_keeps_checkpoints_has_the_same_28_points_for_the_checkpoint_of_no_file_has_no_line(cx: &mut TestAppContext) {
    // Found by the pictures of the first run (a Thread in a git folder, which every turn ends with the footer and the checkpoint of the turn):
    // the checkpoint of no file was taken for a line of its own, the older answer kept its room, and the next row stood 38 points from it.
    let events = vec![user("first"), said(&answer("older")), end(), kept(1), user("second"), said(&answer("last")), end(), kept(2)];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, events);
    size_to(cx, handle, 860.0, 760.0);
    let found = boxes(cx, handle);
    // 0 the user, 1 the older answer, 2 its end, 3 its checkpoint, 4 the user, 5 the last answer, 6 its end, 7 its checkpoint.
    let (older, strip, next) = (at(&found, "chat-said-1"), at(&found, "msg-strip-1"), at(&found, "msg-box-4"));
    assert!((next.1 - bottom(older) - STRIP_GAP).abs() <= 1.0, "the next row is {STRIP_GAP} points under the older answer: {next:?} under {older:?}");
    assert!((strip.1 - bottom(older)).abs() <= 1.0, "the line of the older answer stands under its edge: {strip:?} under {older:?}");
    let (last, line) = (at(&found, "chat-said-5"), at(&found, "msg-strip-5"));
    assert!((line.1 - bottom(last)).abs() <= 1.0, "the last answer keeps its line in the room under it: {line:?} under {last:?}");
}

#[gpui_kit::test]
fn the_last_answer_of_a_turn_that_is_over_keeps_its_line_in_the_room_under_it_and_the_older_one_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, two_turns());
    size_to(cx, handle, 860.0, 760.0);
    let found = boxes(cx, handle);
    let (last, strip, end_row) = (at(&found, "chat-said-4"), at(&found, "msg-strip-4"), at(&found, "chat-footer-5"));
    assert!((strip.1 - bottom(last)).abs() <= 1.0, "the line of the last answer is right under it, as it was: {strip:?} under {last:?}");
    assert!((strip.3 - STRIP).abs() <= 1.0, "{strip:?}");
    assert!((end_row.1 - bottom(last) - STRIP).abs() <= 1.0, "the room for the line is under the answer: {end_row:?} under {last:?}");
    cx.read(|cx| {
        let weak = view.downgrade();
        let item = Item::Said(String::new());
        let facts = strip_facts(4, &item, &weak, cx).expect("facts");
        // Mended to the new fact (his A933g): both lines come with the pointer now, the last answer's no longer stands in the open; what tells them apart is the room.
        assert!(!facts.over, "the last answer keeps its room");
        let facts = strip_facts(1, &item, &weak, cx).expect("facts");
        assert!(facts.over, "the older one keeps no room");
        let _ = &terminal;
    });
}

#[gpui_kit::test]
fn no_row_moves_when_the_pointer_comes_to_the_answer_goes_down_to_the_line_and_leaves(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, two_turns());
    size_to(cx, handle, 860.0, 760.0);
    let before = boxes(cx, handle);
    let (older, strip, copy) = (at(&before, "chat-said-1"), at(&before, "msg-strip-1"), at(&before, "msg-copy-1"));
    let (column, last_line) = (older.0 + 40.0, bottom(older) - 6.0);
    // The path of a hand: onto the answer's last line, across its edge onto the line, onto the button, away.
    let path = [
        ("on the answer", column, last_line),
        ("under the answer", column, bottom(older) + 6.0),
        ("on the button", copy.0 + copy.2 / 2.0, copy.1 + copy.3 / 2.0),
        ("away", 4.0, 4.0),
    ];
    for (place, x, y) in path {
        move_to(cx, handle, x, y);
        let now = boxes(cx, handle);
        assert_eq!(now, before, "a row moved or changed its size with the pointer {place}");
    }
    assert!(last_line < bottom(older) && bottom(older) + 6.0 < bottom(strip), "the path goes from the answer's last line across its edge into the line: {strip:?}");
}

#[gpui_kit::test]
fn the_copy_line_is_reached_from_the_answer_by_the_way_the_pointer_goes_and_a_press_on_it_copies(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, two_turns());
    size_to(cx, handle, 860.0, 760.0);
    let found = boxes(cx, handle);
    let (older, copy) = (at(&found, "chat-said-1"), at(&found, "msg-copy-1"));
    // Down from the answer's last line, across the answer's edge, to the button that is under it: no step of it is on a place that is
    // neither the answer nor the line.
    let mut y = bottom(older) - 6.0;
    while y < copy.1 + copy.3 / 2.0 {
        move_to(cx, handle, copy.0 + copy.2 / 2.0, y);
        y += 3.0;
    }
    let weak = view.downgrade();
    assert!(!cx.read(|cx| strip_facts(1, &Item::Said(String::new()), &weak, cx).expect("facts").copied), "nothing is copied before the press");
    press_at(cx, handle, copy.0 + copy.2 / 2.0, copy.1 + copy.3 / 2.0);
    assert!(cx.read(|cx| strip_facts(1, &Item::Said(String::new()), &weak, cx).expect("facts").copied), "the press on the button, where it stands under the answer, copies");
    // The row after the answer is not pressed by it: it is the user's box and it stays as it was (a press on it would open it for an edit).
    assert!(at(&boxes(cx, handle), "msg-box-3").1 > copy.1 + copy.3 - 1.0, "the box of the next message is under the button");
}

#[gpui_kit::test]
fn a_note_after_an_older_answer_stands_the_lines_room_from_it_and_the_line_stands_between(cx: &mut TestAppContext) {
    let events = vec![
        user("first"),
        said(&answer("older")),
        end(),
        Event::Note { text: "opencode finished its task".into(), bad: true },
        user("second"),
        said(&answer("last")),
        end(),
    ];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, events);
    size_to(cx, handle, 860.0, 760.0);
    let found = boxes(cx, handle);
    let (older, strip, note) = (at(&found, "chat-said-1"), at(&found, "msg-strip-1"), at(&found, "chat-note-3"));
    let gap = note.1 - bottom(older);
    assert!((gap - STRIP_GAP).abs() <= 1.5, "a note is {STRIP_GAP} points under an older answer it follows (the line is between, a note's {NOTE} is for the rest), got {gap}");
    assert!((bottom(strip) - (bottom(older) + STRIP_HANG)).abs() <= 1.0, "the line stands under the answer: {strip:?} under {older:?}");
    assert!(bottom(strip) + STRIP_AIR <= note.1 + 1.0, "and leaves its air over the note: {strip:?} over {note:?}");
}

#[gpui_kit::test]
fn an_answer_gives_up_its_room_when_a_message_comes_after_it_and_no_row_moves_when_the_turn_of_that_message_ends(cx: &mut TestAppContext) {
    let first = vec![user("first"), said(&answer("only")), end()];
    let (_guard, handle, terminal, view) = chat_window(cx, true, first);
    size_to(cx, handle, 860.0, 760.0);
    let found = boxes(cx, handle);
    let (answer_box, strip) = (at(&found, "chat-said-1"), at(&found, "msg-strip-1"));
    let in_flow = strip.1 - bottom(answer_box);
    assert!(in_flow.abs() <= 1.0, "the only answer has its line in the room under it: {strip:?} under {answer_box:?}");
    // A message is sent: the answer has a row after it, and the room goes with the row that comes.
    let hear = |cx: &mut TestAppContext, events: &[Event]| {
        cx.update(|cx| {
            terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
            view.update(cx, |view, cx| view.sync(cx));
        });
    };
    hear(cx, &[user("second")]);
    settle(cx, handle);
    let begun = boxes(cx, handle);
    let (answer_box, strip, next) = (at(&begun, "chat-said-1"), at(&begun, "msg-strip-1"), at(&begun, "msg-box-3"));
    assert!((strip.1 - bottom(answer_box) - in_flow).abs() <= 1.0, "the line is where it was against the answer, the room being gone: {strip:?} under {answer_box:?}");
    // (the line that says `New` stands over a message that came while the window was open, a few points of it: what is looked for is that the
    // 24 points of room and the step are not there)
    let gap = next.1 - bottom(answer_box);
    assert!((STRIP_GAP - 1.0..STRIP_GAP + STRIP / 2.0).contains(&gap), "and the next message stands {STRIP_GAP} points under the answer, and not {} as it did: {gap}", STEP + STRIP);
    let weak = view.downgrade();
    let facts = cx.read(|cx| strip_facts(1, &Item::Said(String::new()), &weak, cx).expect("facts"));
    assert!(facts.over, "the line has no room of its own now that a row comes after the answer, while the turn of that row goes on");
    // The turn is answered and ends: nothing moves.
    hear(cx, &[said(&answer("second")), end()]);
    settle(cx, handle);
    let ended = boxes(cx, handle);
    // (the box of the message is not looked at: the line that says `New` stands over it while the turn goes on, and goes when it ends)
    for name in ["chat-said-1", "msg-strip-1"] {
        assert_eq!(at(&ended, name), at(&begun, name), "{name} did not move when the turn ended");
    }
    let facts = cx.read(|cx| strip_facts(1, &Item::Said(String::new()), &weak, cx).expect("facts"));
    assert!(facts.over, "the first answer is an older one now: it has no room of its own");
    let (last, last_strip) = (at(&ended, "chat-said-4"), at(&ended, "msg-strip-4"));
    assert!((last_strip.1 - bottom(last)).abs() <= 1.0, "the new last answer has its line in the room under it: {last_strip:?} under {last:?}");
}

/// How far under its answer's bottom edge the top of the line `strip` stands.
fn under(found: &Boxes, answer: &str, strip: &str) -> f32 {
    at(found, strip).1 - bottom(at(found, answer))
}

/// The last answer of a turn that is over has its line in flow, in the room under it; a row that comes after it takes the room away and the
/// line goes on standing where it was against the answer, and the answer itself does not move either (the list is short, so it follows
/// nothing; the glide of one that does is in `glide.rs`).
fn the_line_of_the_last_answer_stands_still_when(cx: &mut TestAppContext, arrival: Vec<Event>) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![user("first"), said(&answer("only")), end()]);
    size_to(cx, handle, 860.0, 760.0);
    let before = boxes(cx, handle);
    let flow = under(&before, "chat-said-1", "msg-strip-1");
    assert!(flow.abs() <= 1.0, "the last answer has its line right under it, in its room: {flow}");
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&arrival, cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
    settle(cx, handle);
    let after = boxes(cx, handle);
    let weak = view.downgrade();
    assert!(cx.read(|cx| strip_facts(1, &Item::Said(String::new()), &weak, cx).expect("facts").over), "the room is gone: the row came");
    let now = under(&after, "chat-said-1", "msg-strip-1");
    assert!((now - flow).abs() <= 0.5, "the line was {flow} under the answer's edge, and is {now} when a row comes after it");
    assert_eq!(at(&after, "chat-said-1"), at(&before, "chat-said-1"), "the answer did not move");
    assert_eq!(at(&after, "msg-strip-1"), at(&before, "msg-strip-1"), "and the line did not move on the window");
}

#[gpui_kit::test]
fn the_line_of_the_last_answer_does_not_jump_when_the_next_message_comes(cx: &mut TestAppContext) {
    the_line_of_the_last_answer_stands_still_when(cx, vec![user("second")]);
}

#[gpui_kit::test]
fn the_line_of_the_last_answer_does_not_jump_when_a_note_comes(cx: &mut TestAppContext) {
    the_line_of_the_last_answer_stands_still_when(cx, vec![Event::Note { text: "Plan mode off.".into(), bad: false }]);
}

#[gpui_kit::test]
fn the_line_of_the_last_answer_does_not_jump_when_the_agent_goes_on(cx: &mut TestAppContext) {
    the_line_of_the_last_answer_stands_still_when(cx, vec![said("And one more thing to say.")]);
}
