//! The rows of work say their words at the edge of the prose (his A987a, b2486): a tool row, a thought row and the rows of a group that is open have no picture before
//! their words and nothing that sets them in, so the words of every row begin where the words of an answer do; the rows of an open group are `S1` apart and the first of them
//! stands `STEP` under the line of the group, as Cursor's group does (the study `research117`, p1d1). The chevron of a line that opens (b2487) is in the line all the time, so that
//! nothing moves when it shows, and its mark is drawn only while the pointer is on the line or what it opens is open: whole in the frame in which the pointer comes, with no fade in, and
//! out over `Tempo::COME` (100 ms). What is read is what the window drew: the boxes that the rows name and the opacity that the window recorded for the room of each chevron.

use super::follow_and_line::began;
use super::glyph_field::{pass as step, without_motion};
use super::message_time::{at, boxes, middle, move_to, said, settle, size_to, user};
use super::thought_line::THIRTY_WORDS;
use super::*;
use crate::chat::{Detail, Event};
use std::time::Duration;

/// A call that begins and ends, with the lines that it printed.
fn call(id: &str, title: &str, kind: &str, details: Vec<Detail>) -> [Event; 2] {
    [began(id, title, kind), Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details, stopped: false }]
}

/// A turn at work: what the person said (item 0), a line of the agent's prose (1, the edge that the words of the rows are read against), and then the work that follows it: a thought
/// (2), a read (3), a command (4) and an edit (5), each of which has something to open to.
fn turn_at_work() -> Vec<Event> {
    let mut told = vec![user("tidy the parser"), Event::Started, said("I will read the parser first."), Event::Thought { text: THIRTY_WORDS.into() }];
    told.extend(call("r1", "Read src/parser.rs", "read", vec![Detail::Output("fn parse() {}".into())]));
    told.extend(call("c1", "Run cargo test", "execute", vec![Detail::Output("test result: ok".into())]));
    told.extend(call("e1", "Edited src/lib.rs", "edit", vec![Detail::File("/w/src/lib.rs".into()), Detail::Removed("old".into()), Detail::Added("new".into())]));
    told
}

/// Time goes by on both clocks, and the Thread is drawn again at it.
fn later(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, ms: u64) {
    step(cx, Duration::from_millis(ms));
    cx.update(|cx| view.update(cx, |_, cx| cx.notify()));
    settle(cx, handle);
}

/// How clear the chevron of this name is drawn: the opacity that the window recorded for the room of it in its last frame.
fn clear(name: &str) -> f32 {
    crate::probe::drawn_of(name).unwrap_or_else(|| panic!("the room of {name} is drawn")).4
}

fn is(name: &str, level: f32) -> bool {
    (clear(name) - level).abs() < 1e-3
}

/// The words of a row begin where the prose begins, to what the eye cannot tell.
fn near(found: f32, edge: f32, what: &str) {
    assert!((found - edge).abs() <= 0.5, "{what}: its words begin at {found}, and the prose begins at {edge}");
}

/// The window, and the group of work that it holds opened: the line of the run is item 2 and the rows under it are the items 2 (the thought, the row under the line), 3, 4 and 5.
fn opened(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let (guard, handle, _terminal, view) = grouped_window(cx, true, turn_at_work());
    size_to(cx, handle, 860.0, 1_100.0);
    later(cx, handle, &view, 2_000);
    cx.update_window(handle, |_, window, cx| super::edit_and_revert::click_named(window, cx, "chat-fold-2")).unwrap();
    move_to(cx, handle, 4.0, 4.0);
    later(cx, handle, &view, 800);
    (guard, handle, view)
}

#[gpui_kit::test]
fn the_words_of_a_row_of_a_group_that_is_open_begin_at_the_edge_of_the_prose_the_first_row_is_a_step_under_the_line_and_the_rows_are_four_apart(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _view) = opened(cx);
    let found = boxes(cx, handle);
    // The edge of the prose: the text edge, in from the column's edge where his own box stands, and where the words of the answer above the group stand.
    let edge = at(&found, "msg-box-0").0 + user_box::TEXT_IN;
    near(at(&found, "chat-said-1").0, edge, "the answer above the group");
    // The line of the group hangs out to the left by the room round its words, and its words begin at the edge.
    near(at(&found, "chat-fold-2").0 + user_box::OUTDENT, edge, "the line of the group");
    // The thought under the line, and the three calls under it: no picture and no inset, in a group that is open.
    near(at(&found, "chat-thinking-label-2").0, edge, "the thought");
    for (item, what) in [(3, "the read"), (4, "the command"), (5, "the edit")] {
        near(at(&found, &format!("chat-verb-{item}")).0, edge, what);
        near(at(&found, &format!("chat-tool-{item}")).0 + user_box::OUTDENT, edge, &format!("the line of {what}"));
    }
    // The first row is `STEP` under the line, and the rows are `S1` from one another, the room of a row being 24 of its box of 26 (the margins of -1).
    let row = rich::TOOL_BOX - 2.0;
    let (fold, thought) = (at(&found, "chat-fold-2"), at(&found, "chat-thought-2"));
    assert!((thought.1 - fold.1 - (row + STEP)).abs() <= 0.5, "the first row of the group is {STEP} under the line: the line is at {fold:?}, the thought at {thought:?}");
    let mut above = thought;
    for item in [3, 4, 5] {
        let this = at(&found, &format!("chat-tool-{item}"));
        assert!((this.1 - above.1 - (row + S1)).abs() <= 0.5, "the row {item} is {S1} under the row before it: {above:?} and {this:?}");
        above = this;
    }
}

#[gpui_kit::test]
fn the_words_of_a_call_and_of_a_thought_that_stand_alone_begin_at_the_edge_of_the_prose_too(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    // A Thread that has a row for each call (what a test's config says): no line of a group, and the rows are the plain rows of the list.
    let (_guard, handle, _terminal, view) = chat_window(cx, true, turn_at_work());
    size_to(cx, handle, 860.0, 1_100.0);
    later(cx, handle, &view, 2_000);
    let found = boxes(cx, handle);
    let edge = at(&found, "msg-box-0").0 + user_box::TEXT_IN;
    near(at(&found, "chat-thinking-label-2").0, edge, "the thought");
    for (item, what) in [(3, "the read"), (4, "the command"), (5, "the edit")] {
        near(at(&found, &format!("chat-verb-{item}")).0, edge, what);
    }
    // The pictures are gone: nothing stands before the verb in its line but the room of the one outdent.
    let line = at(&found, "chat-tool-3");
    assert!((at(&found, "chat-verb-3").0 - line.0 - user_box::OUTDENT).abs() <= 0.5, "no picture stands before the verb: the line is at {line:?}");
}

/// What the chevron of the line `line` does as the pointer comes onto it and goes: the room is where it was, the mark is clear before, whole in the frame in which the pointer comes,
/// there and whole in the frame in which it goes, on its way out 50 ms after, and clear at 110 ms.
fn comes_and_goes(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, what: &str, chevron: &str, line: &str, others: &[&str]) {
    let room = at(&boxes(cx, handle), chevron);
    assert!(is(chevron, 0.0), "{what}: the mark is clear while the pointer is elsewhere: {}", clear(chevron));
    let (x, y) = middle(at(&boxes(cx, handle), line));
    move_to(cx, handle, x, y);
    assert!(is(chevron, 1.0), "{what}: the mark is whole in the frame in which the pointer comes, with no fade in: {}", clear(chevron));
    assert_eq!(at(&boxes(cx, handle), chevron), room, "{what}: nothing moves when the mark shows: the room of the chevron stands where it stood");
    for other in others {
        assert!(is(other, 0.0), "{what}: the mark of {other} is clear, the pointer is not on that line: {}", clear(other));
    }
    move_to(cx, handle, 4.0, 4.0);
    assert!(clear(chevron) > 0.95, "{what}: the pointer has just gone, the mark is still there and not gone in one frame: {}", clear(chevron));
    later(cx, handle, view, 50);
    let fading = clear(chevron);
    assert!(fading > 0.01 && fading < 0.99, "{what}: 50 ms after the pointer went the mark is on its way out: {fading}");
    later(cx, handle, view, 60);
    assert!(is(chevron, 0.0), "{what}: 110 ms after, it is gone: {}", clear(chevron));
    assert_eq!(at(&boxes(cx, handle), chevron), room, "{what}: and its room is still there");
}

#[gpui_kit::test]
fn the_chevron_of_a_line_that_opens_has_its_room_all_the_time_and_its_mark_only_under_the_pointer_or_while_it_is_open(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = opened(cx);
    // The group is open, and its line shows it: the mark is whole with the pointer away. The rows under it are shut, and theirs are not.
    assert!(is("chat-runchevron-2", 1.0), "the line of a group that is open has its chevron: {}", clear("chat-runchevron-2"));
    let rows = ["chat-thought-chevron-2", "chat-line-chevron-3", "chat-line-chevron-4", "chat-line-chevron-5"];
    for row in rows {
        assert!(is(row, 0.0), "the row that is shut, with the pointer away, has the room of its chevron and no mark: {row} {}", clear(row));
    }
    comes_and_goes(cx, handle, &view, "the thought", "chat-thought-chevron-2", "chat-thought-2", &["chat-line-chevron-3", "chat-line-chevron-4"]);
    comes_and_goes(cx, handle, &view, "the read", "chat-line-chevron-3", "chat-tool-3", &["chat-thought-chevron-2", "chat-line-chevron-4"]);
    comes_and_goes(cx, handle, &view, "the edit", "chat-line-chevron-5", "chat-tool-5", &["chat-thought-chevron-2", "chat-line-chevron-3"]);

    // A row that is opened keeps its mark with the pointer away, and loses it again when it is shut.
    cx.update_window(handle, |_, window, cx| super::edit_and_revert::click_named(window, cx, "chat-tool-4")).unwrap();
    move_to(cx, handle, 4.0, 4.0);
    later(cx, handle, &view, 800);
    assert!(is("chat-line-chevron-4", 1.0), "the row that is open has its chevron with the pointer away: {}", clear("chat-line-chevron-4"));
    cx.update_window(handle, |_, window, cx| super::edit_and_revert::click_named(window, cx, "chat-tool-4")).unwrap();
    move_to(cx, handle, 4.0, 4.0);
    later(cx, handle, &view, 800);
    // The mark stays while the row shuts (150 ms) and goes out over `Tempo::COME` after that: the frame in which the shut ends is where the fade begins.
    later(cx, handle, &view, 110);
    assert!(is("chat-line-chevron-4", 0.0), "and not when it is shut: {}", clear("chat-line-chevron-4"));

    // The line of the group is shut again, and its mark goes with the open.
    cx.update_window(handle, |_, window, cx| super::edit_and_revert::click_named(window, cx, "chat-fold-2")).unwrap();
    move_to(cx, handle, 4.0, 4.0);
    later(cx, handle, &view, 800);
    later(cx, handle, &view, 110);
    let room = at(&boxes(cx, handle), "chat-runchevron-2");
    assert!(is("chat-runchevron-2", 0.0), "the line of a group that is shut has the room of its chevron and no mark: {}", clear("chat-runchevron-2"));
    comes_and_goes(cx, handle, &view, "the line of the group", "chat-runchevron-2", "chat-fold-2", &[]);
    assert_eq!(at(&boxes(cx, handle), "chat-runchevron-2"), room, "the chevron of the line stands where it stood");
}

#[gpui_kit::test]
fn where_motion_is_not_wanted_the_mark_of_a_chevron_is_there_in_the_frame_that_the_pointer_comes_and_gone_in_the_frame_that_it_goes(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _view) = opened(cx);
    without_motion(cx, |cx| {
        for (chevron, line) in [("chat-thought-chevron-2", "chat-thought-2"), ("chat-line-chevron-3", "chat-tool-3")] {
            let (x, y) = middle(at(&boxes(cx, handle), line));
            move_to(cx, handle, x, y);
            assert!(is(chevron, 1.0), "no motion is wanted: {chevron} is whole in the frame that the pointer comes: {}", clear(chevron));
            move_to(cx, handle, 4.0, 4.0);
            assert!(is(chevron, 0.0), "and gone in the frame that it goes: {}", clear(chevron));
        }
    });
}
