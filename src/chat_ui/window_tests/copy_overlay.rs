//! The copy line under an answer (`fix8_copy_overlay`): every answer, the older ones too, keeps the room of its line in its own row (`STRIP_HANG`), at the same place whether a row
//! comes after it or not, and the next row stands a step from that room like every row, so no row is under the line or over it. The line is lit by the pointer being on the
//! answer or on the line itself, and no row moves when it shows (his A933g). The rule that says which answer has a row after it is `list_slots::row_after_answer` (`tests/strip_over.rs`).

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

/// Where the top of a copy line stands against its answer's bottom edge: the part of the line that is over the answer's last line box is above the edge.
const LINE_TOP: f32 = STRIP_HANG - STRIP;

fn at(found: &Boxes, name: &str) -> (f32, f32, f32, f32) {
    found.get(name).copied().unwrap_or_else(|| panic!("{name} is not drawn: {:?}", found.keys().collect::<Vec<_>>()))
}

fn bottom(one: (f32, f32, f32, f32)) -> f32 {
    one.1 + one.3
}

#[gpui_kit::test]
fn every_answer_keeps_its_line_in_the_room_under_it_and_the_row_after_an_older_one_is_under_the_line(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, two_turns());
    size_to(cx, handle, 860.0, 760.0);
    let found = boxes(cx, handle);
    let (last, strip, end_row) = (at(&found, "chat-said-4"), at(&found, "msg-strip-4"), at(&found, "chat-footer-5"));
    assert!((strip.1 - bottom(last) - LINE_TOP).abs() <= 1.0, "the line of the last answer is where a hanging one is, against its answer: {strip:?} under {last:?}");
    assert!((strip.3 - STRIP).abs() <= 1.0, "{strip:?}");
    assert!((end_row.1 - bottom(last) - STRIP_HANG).abs() <= 1.0, "the room for the line is under the answer: {end_row:?} under {last:?}");
    // Mended to the new fact (the hanging line is gone, the older answer keeps its room in its row as the last one does): the older answer's line is where the last one's is against its
    // answer, and the next message is under the line, never under the words of it or over its buttons.
    let (older, older_strip, next) = (at(&found, "chat-said-1"), at(&found, "msg-strip-1"), at(&found, "msg-box-3"));
    assert!((older_strip.1 - bottom(older) - LINE_TOP).abs() <= 1.0, "the older answer's line stands as the last one's: {older_strip:?} under {older:?}");
    assert!(next.1 >= bottom(older_strip), "the next message is under the older answer's line, not over it: {next:?} under {older_strip:?}");
    cx.read(|cx| {
        let weak = view.downgrade();
        let item = Item::Said(String::new());
        let facts = strip_facts(4, &item, &weak, cx).expect("facts");
        // Mended to the new fact (his A933g): both lines come with the pointer now, the last answer's no longer stands in the open; what tells them apart is a row after the answer.
        assert!(!facts.over, "no row follows the last answer");
        let facts = strip_facts(1, &item, &weak, cx).expect("facts");
        assert!(facts.over, "a row follows the older one");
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
    assert!(at(&boxes(cx, handle), "msg-box-3").1 > copy.1 + copy.3 / 2.0, "the box of the next message begins under the middle of the button, where the press is");
}

#[gpui_kit::test]
fn a_message_that_comes_after_an_answer_takes_no_room_from_its_line_and_no_row_moves_when_the_turn_of_that_message_ends(cx: &mut TestAppContext) {
    let first = vec![user("first"), said(&answer("only")), end()];
    let (_guard, handle, terminal, view) = chat_window(cx, true, first);
    size_to(cx, handle, 860.0, 760.0);
    let found = boxes(cx, handle);
    let (answer_box, strip) = (at(&found, "chat-said-1"), at(&found, "msg-strip-1"));
    let in_flow = strip.1 - bottom(answer_box);
    assert!((in_flow - LINE_TOP).abs() <= 1.0, "the only answer has its line in the room under it: {strip:?} under {answer_box:?}");
    // A message is sent: the answer has a row after it, and its room stays.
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
    assert!((strip.1 - bottom(answer_box) - in_flow).abs() <= 1.0, "the line is where it was against the answer, the room staying: {strip:?} under {answer_box:?}");
    // DELETED (rule 8, a pin of look, b4720): the next message standing `STRIP_GAP` under the answer, the room that the line asked for above it. DELETED with the hanging line: the next message
    // standing less than `STEP + STRIP` under the answer, the line being hung over the step. What holds is that the message is under the line.
    assert!(next.1 >= bottom(strip), "and the next message is under the line, which is in the answer's room: {next:?} under {strip:?}");
    let weak = view.downgrade();
    let facts = cx.read(|cx| strip_facts(1, &Item::Said(String::new()), &weak, cx).expect("facts"));
    assert!(facts.over, "a row comes after the answer, while the turn of that row goes on");
    // The turn is answered and ends: nothing moves.
    hear(cx, &[said(&answer("second")), end()]);
    settle(cx, handle);
    let ended = boxes(cx, handle);
    // (the box of the message is not looked at: the line that says `New` stands over it while the turn goes on, and goes when it ends)
    for name in ["chat-said-1", "msg-strip-1"] {
        assert_eq!(at(&ended, name), at(&begun, name), "{name} did not move when the turn ended");
    }
    let facts = cx.read(|cx| strip_facts(1, &Item::Said(String::new()), &weak, cx).expect("facts"));
    assert!(facts.over, "the first answer is an older one now: a row follows it");
    let (last, last_strip) = (at(&ended, "chat-said-4"), at(&ended, "msg-strip-4"));
    assert!((last_strip.1 - bottom(last) - LINE_TOP).abs() <= 1.0, "the new last answer has its line in the room under it: {last_strip:?} under {last:?}");
}

/// How far under its answer's bottom edge the top of the line `strip` stands.
fn under(found: &Boxes, answer: &str, strip: &str) -> f32 {
    at(found, strip).1 - bottom(at(found, answer))
}

/// The last answer of a turn that is over has its line in flow, in the room under it; a row that comes after it takes nothing from the room and the
/// line goes on standing where it was against the answer, and the answer itself does not move either (the list is short, so it follows
/// nothing; the glide of one that does is in `glide.rs`).
fn the_line_of_the_last_answer_stands_still_when(cx: &mut TestAppContext, arrival: Vec<Event>) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![user("first"), said(&answer("only")), end()]);
    size_to(cx, handle, 860.0, 760.0);
    let before = boxes(cx, handle);
    let flow = under(&before, "chat-said-1", "msg-strip-1");
    assert!((flow - LINE_TOP).abs() <= 1.0, "the last answer has its line under it, in its room: {flow}");
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&arrival, cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
    settle(cx, handle);
    let after = boxes(cx, handle);
    let weak = view.downgrade();
    assert!(cx.read(|cx| strip_facts(1, &Item::Said(String::new()), &weak, cx).expect("facts").over), "a row follows the answer: the row came");
    let now = under(&after, "chat-said-1", "msg-strip-1");
    assert!((now - flow).abs() <= 0.5, "the line was {flow} under the answer's edge, and is {now} when a row comes after it");
    assert_eq!(at(&after, "chat-said-1"), at(&before, "chat-said-1"), "the answer did not move");
    assert_eq!(at(&after, "msg-strip-1"), at(&before, "msg-strip-1"), "and the line did not move on the window");
}

/// The Thread of a conversation that went on with another agent (the owner's picture of one carried from Droid to Hermes Agent): under the last answer of the first agent stand the
/// caption `Continued with Hermes Agent ...` and, under that, the card of what the second was handed. The copy icon of that older answer stood so near the caption that it was drawn on it: a note
/// stood its own `NOTE` from the answer, where every other row stands a step. The caption stands the room that his next message stands
/// under an older answer, and the middle of the copy button, where a press lands, is above its words.
#[gpui_kit::test]
fn the_caption_of_a_thread_carried_on_from_another_agent_has_the_copy_icon_of_the_answer_above_it_and_not_on_it(cx: &mut TestAppContext) {
    // What a row stands under an older answer: his next message, in a Thread whose turns are over.
    let room = {
        let (_guard, handle, _terminal, _view) = chat_window(cx, true, two_turns());
        size_to(cx, handle, 860.0, 760.0);
        let found = boxes(cx, handle);
        at(&found, "msg-box-3").1 - bottom(at(&found, "chat-said-1"))
    };
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![user("first"), said(&answer("older")), end()]);
    let pointer = crate::handoff::first_prompt("Droid", "/w", crate::handoff::Where::File(std::path::Path::new("/data/handoffs/brief.md")));
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.chat_put(Item::Note { text: "Continued with Hermes Agent \u{b7} Everything".into(), bad: false }, cx);
            terminal.hears(&[user(&pointer)], cx);
        });
        view.update(cx, |view, cx| view.sync(cx));
    });
    size_to(cx, handle, 860.0, 760.0);
    let found = boxes(cx, handle);
    // 0 the user, 1 the older answer, 2 its end (no height), 3 the caption, 4 the card of what the second agent was handed.
    let (older, copy, caption) = (at(&found, "chat-said-1"), at(&found, "msg-copy-1"), at(&found, "chat-note-3"));
    assert!((caption.1 - bottom(older) - room).abs() <= 1.0, "the caption stands {} under the older answer, where his next message stands {room}: {caption:?} under {older:?}", caption.1 - bottom(older));
    assert!(copy.1 + copy.3 / 2.0 < caption.1, "the middle of the copy button of the older answer is over the words of the caption under it: {copy:?} {caption:?}");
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
