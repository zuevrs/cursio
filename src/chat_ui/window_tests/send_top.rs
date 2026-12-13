//! The message that was sent stands at the top of the Thread with room under it, and the page does not move under the reader while the answer grows into that room and past it
//! (`send_top`, `scroller::page`). The agent is told by hand, a chunk of the answer at a time, whatever the size of the chunk: the message of the very first frame after a chunk is where
//! the frames after it keep it (the room is worked out from the pass that lays the rows out; the words of the answer reach their box a frame later), the message never goes down, it goes
//! up by no more than the answer grew, and it stands while the answer is over the field.

use super::jump_glide::Quiet;
use super::*;
use crate::chat::{Event, How};
use std::collections::BTreeMap;

type Boxes = BTreeMap<String, (f32, f32, f32, f32)>;

/// How many finished turns the Thread has before the message is sent: its items are 0 to `3 * TURNS - 1`, and the message that is sent is the item `3 * TURNS`.
const TURNS: usize = 12;

pub(super) fn turns() -> Vec<Event> {
    let mut said = Vec::new();
    for n in 0..TURNS {
        said.push(Event::User { text: format!("message {n}"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Answer {n}: what was found in the files, in a few words."), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

/// A paragraph that is more than one line at this width and less than three.
pub(super) fn paragraph(n: usize) -> String {
    format!("Paragraph {n} says one thing, and then another thing, and then a third, in words enough to be more than a line at this width and less than three.\n\n")
}

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..4 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
    }
}

/// The boxes of exactly one frame, the first after whatever was told.
fn first_frame(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        crate::probe::forget();
        window.render_frame(cx);
        boxes_drawn()
    })
    .unwrap()
}

fn settled(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    settle(cx, handle);
    cx.update_window(handle, |_, window, cx| frames_of(window, cx)).unwrap()
}

fn at(found: &Boxes, name: &str) -> (f32, f32, f32, f32) {
    found.get(name).copied().unwrap_or_else(|| panic!("{name} is not drawn: {:?}", found.keys().collect::<Vec<_>>()))
}

fn bottom(one: (f32, f32, f32, f32)) -> f32 {
    one.1 + one.3
}

/// Where the page stands in a frame, by the numbers of the list and not by the box of a row: a message that has gone up over the top of the box is not drawn, and an answer of more than a
/// few paragraphs is a row for each block of it (`said_part_row`), of which only the first has the name that a test could ask for.
#[derive(Clone, Copy, Debug)]
struct Page {
    /// How far the box of the list is from the top of its rows.
    offset: f32,
    /// How tall the rows are, with the padding and the room under them.
    rows: f32,
    /// Whether a page is held: the room under the answer is not used up.
    held: bool,
    /// How much of the end of the rows is room that the page keeps.
    room: f32,
}

fn page_of(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Page {
    cx.update(|cx| {
        let this = view.read(cx);
        let list = this.list.read(cx);
        Page { offset: list.offset(), rows: list.extent().1, held: list.page_row().is_some(), room: this.rest.top.shared.room() }
    })
}

/// Whether words of the Thread are drawn in a frame: the message that was sent while it is in sight, and the blocks of the answer, which are what is in sight once the message is over the box.
fn something_is_read(found: &Boxes) -> bool {
    found.keys().any(|name| name.starts_with("msg-box-") || name.starts_with("chat-prose-"))
}

/// The agent tells, and the executor has its turn before a frame is drawn, as it has between two frames of the window: the words of a row reach what draws them in a task of their own, so
/// that the first frame after a chunk that came with no turn of the executor between shows the chunk before it, and a run of such frames piles up what the executor was not let do.
fn tell(cx: &mut TestAppContext, terminal: &Entity<Terminal>, view: &Entity<ChatView>, events: &[Event]) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
        view.update(cx, |view, cx| {
            view.sync(cx);
            cx.notify();
        });
    });
    cx.run_until_parked();
}

/// A step of the wheel that takes the reader 160 points up, at the middle of the list.
fn wheel_up(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        let event = gpui_kit::ScrollEvent {
            position: gpui_kit::point(px(500.0), px(300.0)),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(160.0))),
            modifiers: gpui_kit::Modifiers::none(),
            touch_phase: gpui_kit::TouchPhase::Moved,
            source: gpui_kit::ScrollSource::Pointer,
        };
        window.dispatch_event(gpui_kit::PlatformInput::Scroll(event), cx);
    })
    .unwrap();
}

/// He writes `go` and sends it, and the agent tells the message back with the first paragraph of its answer. Returns the names of the message's box and of the answer's.
fn send_and_begin(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>) -> (String, String) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("go", window, cx));
            view.send(window, cx);
        });
    })
    .unwrap();
    let ask = 3 * TURNS;
    tell(cx, terminal, view, &[Event::Started, Event::User { text: "go".into(), queued: false, files: Vec::new() }, Event::Said { text: paragraph(0), fresh: true }]);
    (format!("msg-box-{ask}"), format!("chat-said-{}", ask + 1))
}

#[gpui_kit::test]
fn a_sent_message_goes_to_the_top_and_nothing_older_is_in_sight(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, turns());
    // Mended to the new fact (the boxes of a pane whose width changed go to their rows' heights in a move of 120 ms, and the words of an answer are shown at a pace): the window asks for less motion,
    // where a row has the height that it says in the frame in which it says it, which is what these pins are about.
    let _quiet = Quiet::on(cx);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(640.0)));
        window.bounds_changed(cx);
    })
    .unwrap();
    settle(cx, handle);
    let (ask, answer) = send_and_begin(cx, handle, &terminal, &view);
    let found = first_frame(cx, handle);
    let (message, text) = (at(&found, &ask), at(&found, &answer));
    assert!(text.1 >= bottom(message), "the answer is under the message: {text:?} under {message:?}");
    // What was before the message is above the window's list, out of sight: no older message stands above it where the reader looks.
    for older in 0..TURNS {
        if let Some(old) = found.get(&format!("msg-box-{}", 3 * older)) {
            assert!(old.1 + old.3 <= message.1 + 0.5, "the older message {older} is not under the new one: {old:?} against {message:?}");
        }
    }
    let rest = settled(cx, handle);
    assert_eq!(at(&rest, &ask), message, "the very first frame already has the message where the frames after it keep it");
}

#[gpui_kit::test]
fn the_message_goes_up_by_no_more_than_the_answer_grew_and_stands_while_the_answer_is_over_the_field_whatever_the_chunk(cx: &mut TestAppContext) {
    for chunk in [1usize, 2, 4, 9] {
        let (_guard, handle, terminal, view) = chat_window(cx, true, turns());
        let _quiet = Quiet::on(cx);
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(860.0), px(640.0)));
            window.bounds_changed(cx);
        })
        .unwrap();
        settle(cx, handle);
        let (ask, _answer) = send_and_begin(cx, handle, &terminal, &view);
        let begun = settled(cx, handle);
        let message = at(&begun, &ask);
        let mut before = page_of(cx, &view);
        let mut went_up = 0.0f32;
        let mut moved_at_all = false;
        let mut n = 1usize;
        while n < 120 {
            let text: String = (n..n + chunk).map(paragraph).collect();
            tell(cx, &terminal, &view, &[Event::Said { text, fresh: false }]);
            n += chunk;
            let first_found = first_frame(cx, handle);
            let first = page_of(cx, &view);
            let rest = settled(cx, handle);
            let page = page_of(cx, &view);
            // MENDED to the new fact: the page is read by the numbers of the list. Once the answer has outgrown its room the message is over the top of the box and no row of the list is drawn
            // for it (an answer of more than a few paragraphs is a row for each block, and only the first has a name), so there is no box of the message to ask for; the words that are drawn
            // are the blocks of the answer, and the message is where the list's offset says it is. The first frame after a chunk has the page where the frames after it keep it, as before.
            assert!(something_is_read(&first_found) && something_is_read(&rest), "chunk {chunk}, paragraph {n}: no words of the Thread are drawn");
            assert!((first.offset - page.offset).abs() <= 0.5, "chunk {chunk}, paragraph {n}: the first frame has the page at {} where the frames after it keep it, at {}", first.offset, page.offset);
            let up = page.offset - before.offset;
            let grew = page.rows - before.rows;
            assert!(up >= -0.5, "chunk {chunk}, paragraph {n}: the message goes down by {} ({:?} to {page:?})", -up, before);
            assert!(up <= grew.max(0.0) + 1.0, "chunk {chunk}, paragraph {n}: the message goes up by {up} where the answer grew by {grew}");
            // The message stands only while the page is held, that is while the answer has room under it that is not used up, and then it stands where he put it.
            if up > 0.5 {
                moved_at_all = true;
            } else {
                assert!(page.held && page.room > 0.0, "chunk {chunk}, paragraph {n}: the message stood while the page was given up: {page:?}");
                assert_eq!(at(&rest, &ask), message, "chunk {chunk}, paragraph {n}: the message stood, and not where he put it");
            }
            went_up += up.max(0.0);
            before = page;
        }
        assert!(moved_at_all, "chunk {chunk}: the answer was longer than the box, so the message went up at some time ({went_up} in all)");
        // The turn ends: the room that is left, if any, is gone, and the message does not move for it by more than the room that the line kept.
        settled(cx, handle);
        let before_end = page_of(cx, &view);
        tell(cx, &terminal, &view, &[Event::Done { how: How::Fine, words: "done".into(), secs: 3 }]);
        settled(cx, handle);
        let after_end = page_of(cx, &view);
        assert!((before_end.offset - after_end.offset).abs() <= 40.0, "chunk {chunk}: the end of the turn moves the message by {}: {before_end:?} to {after_end:?}", before_end.offset - after_end.offset);
    }
}

#[gpui_kit::test]
fn a_reader_who_moved_off_the_page_is_not_taken_back_to_it_or_to_the_end_while_the_answer_goes_on(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, turns());
    let _quiet = Quiet::on(cx);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(640.0)));
        window.bounds_changed(cx);
    })
    .unwrap();
    settle(cx, handle);
    let (ask, _answer) = send_and_begin(cx, handle, &terminal, &view);
    settled(cx, handle);
    // He scrolls up to the turns before: a step of the wheel of his own.
    wheel_up(cx, handle);
    let away = settled(cx, handle);
    // What he reads: the last message of his before the one that was sent that is in sight.
    let read = (0..TURNS).rev().map(|turn| format!("msg-box-{}", 3 * turn)).find(|name| away.contains_key(name)).expect("an older message is in sight where he scrolled to");
    let older = at(&away, &read);
    for n in 1..40usize {
        tell(cx, &terminal, &view, &[Event::Said { text: paragraph(n), fresh: false }]);
        let now = first_frame(cx, handle);
        assert_eq!(at(&now, &read), older, "paragraph {n}: what he reads has not moved: {older:?}");
    }
    let rest = settled(cx, handle);
    assert_eq!(at(&rest, &read), older, "and it stands still when the frames have settled");
    assert!(rest.get(&ask).is_none_or(|message| message.1 > older.1), "the message he sent is under what he reads: it did not take him back");
}
