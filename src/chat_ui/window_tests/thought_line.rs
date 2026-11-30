//! A thought is ONE dim line, and its words are behind a press (`build120_thread_calm`, t1; his form `thread_calm`, Q1 A, as T3 Code, Synara
//! and MonoCode show it): while the agent thinks the row is `Thinking` and nothing more, at the thought's end it says `Thought 4s` and nothing
//! folds (there is no open body to fold), and a reader who pressed it open keeps it open until he shuts it. The words are still the Find's.

use super::follow_and_line::began;
use super::*;
use crate::chat::How;
use crate::widgets::{self, Tempo};
use std::time::Duration;

pub(super) type Drawn = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;

pub(super) fn message(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

pub(super) fn ended(id: &str, title: &str) -> Event {
    Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details: Vec::new(), stopped: false }
}

/// A thought of thirty words and a title: at the width of this pane its words take three lines or more.
pub(super) const THIRTY_WORDS: &str = "**Mapping the loader**\n\nI should read how a line is taken by the parser, then look where a blank line is looked for in the loop, and check the end of a file.";

/// How tall the row of the item `item` was drawn in the last frame, when it was drawn.
pub(super) fn row_height(view: &Entity<ChatView>, item: usize, cx: &App) -> Option<f32> {
    view.read(cx).spans.borrow().rows().iter().find(|(ix, ..)| *ix == item).map(|(_, top, bottom)| bottom - top)
}

/// The window resized and drawn until it is at rest.
pub(super) fn at_rest(window: &mut Window, cx: &mut App) -> Drawn {
    window.resize(gpui_kit::size(px(560.0), px(700.0)));
    window.bounds_changed(cx);
    for _ in 0..3 {
        window.render_frame(cx);
        widgets::advance_clock(Tempo::LEAVE.time);
    }
    frames_of(window, cx)
}

/// What the window is told, and one frame drawn after it.
pub(super) fn tell(window: &mut Window, cx: &mut App, terminal: &Entity<Terminal>, view: &Entity<ChatView>, told: Vec<Event>) {
    terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
    view.update(cx, |view, cx| view.sync(cx));
    window.render_frame(cx);
}

/// One frame of the screen after `ms` of the window's clock, and the boxes that it drew.
pub(super) fn after(window: &mut Window, cx: &mut App, ms: u64) -> Drawn {
    widgets::advance_clock(Duration::from_millis(ms));
    window.render_frame(cx);
    boxes_drawn()
}

/// A second of the clock, in frames of 50 ms.
pub(super) fn a_second(window: &mut Window, cx: &mut App) -> Vec<Drawn> {
    (0..20).map(|_| after(window, cx, 50)).collect()
}

/// The box of the thing that a script knows by `name`, in the frame that drew `boxes`.
pub(super) fn height(boxes: &Drawn, name: &str) -> Option<f32> {
    boxes.get(name).map(|place| place.3)
}

#[gpui_kit::test]
fn a_thought_is_one_line_while_the_turn_is_open_and_as_tall_as_its_words_after_a_press(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![message("think about it"), Event::Started, Event::Thought { text: THIRTY_WORDS.into() }]);
    cx.update_window(handle, |_, window, cx| {
        let shut = at_rest(window, cx);
        assert!(terminal.read(cx).chat().is_some_and(|log| log.working.is_some()), "the turn is open: the thought is the last thing of a turn at work");
        // One line: the header of a row of a call, and nothing under it; the row is the gap above it, the line, and the room that the live line takes.
        assert_eq!(height(&shut, "chat-thought-1"), Some(rich::TOOL_BOX), "its line is drawn, as tall as the line of a call: {:?}", shut.keys().collect::<Vec<_>>());
        assert!(!shut.contains_key("chat-thought-body-1") && !shut.contains_key("chat-thought-line-1"), "its words are behind a press: {:?}", shut.keys().collect::<Vec<_>>());
        let one_line = row_height(&view, 1, cx).expect("the row of the thought is drawn");
        let gap = view.read(cx).slots[1].gap;
        assert!(one_line <= gap + rich::TOOL_BOX + crate::chat_ui::live_line::ROOM + 1.0, "the row is the line and no more: {one_line} high, over a gap of {gap}");

        // A press opens it, in the move that every row opens in, and the row is as tall as its words.
        super::edit_and_revert::click_named(window, cx, "chat-thought-1");
        let moving = after(window, cx, 50);
        assert!(moving.contains_key("chat-thought-body-1"), "the press begins the move at once: {:?}", moving.keys().collect::<Vec<_>>());
        a_second(window, cx);
        let open = frames_of(window, cx);
        let whole = row_height(&view, 1, cx).expect("the row of the thought is drawn");
        let body = open.get("chat-thought-body-1").copied().unwrap_or_else(|| panic!("the words are drawn after the press: {:?}", open.keys().collect::<Vec<_>>()));
        assert!(body.3 >= 2.0 * CODE * PROSE_LINE, "the words take more than a line: {body:?}");
        assert!((whole - one_line - body.3).abs() <= 2.0 * S1, "the row is the line and its words: {one_line} and {} make {whole}", body.3);

        // A second press shuts it again, to the one line.
        super::edit_and_revert::click_named(window, cx, "chat-thought-1");
        a_second(window, cx);
        let again = frames_of(window, cx);
        assert!(!again.contains_key("chat-thought-body-1"), "shut by a press: {:?}", again.keys().collect::<Vec<_>>());
        assert!((row_height(&view, 1, cx).expect("drawn") - one_line).abs() <= 0.5, "and one line tall again");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thought_that_ends_folds_nothing_and_one_that_was_opened_stays_open_until_it_is_shut_or_its_group_is_at_the_end_of_the_turn(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![message("think about it"), Event::Started, Event::Thought { text: THIRTY_WORDS.into() }]);
    cx.update_window(handle, |_, window, cx| {
        let shut = at_rest(window, cx);
        // The reader opens the thought while it is thought.
        super::edit_and_revert::click_named(window, cx, "chat-thought-1");
        a_second(window, cx);
        let opened = frames_of(window, cx);
        let words = height(&opened, "chat-thought-body-1").unwrap_or_else(|| panic!("the words are shown after the press: {:?}", opened.keys().collect::<Vec<_>>()));
        assert!(words > height(&shut, "chat-thought-1").unwrap_or_default(), "the words are taller than the line: {words}");
        // The call comes (and the thought is over: `Thought 4s`) and the agent says a line. After each the body is the same, in every frame of the second that follows: it did not fold,
        // and nothing of it was held as a preview. MENDED to the new fact (b2494, his A987a): a thought with ONE call after it is a group line (`Ran 1 command`) that stands open while the turn
        // goes on, with the thought and the call as its rows; the end of the turn is no step of this list any more, it shuts the group (below).
        let steps = [
            vec![began("t1", "Read src/parser.rs", "read"), ended("t1", "Read src/parser.rs")],
            vec![Event::Said { text: "It stops at the first blank line.".into(), fresh: true }],
        ];
        for (step, events) in steps.into_iter().enumerate() {
            tell(window, cx, &terminal, &view, events);
            let heights: Vec<Option<f32>> = a_second(window, cx).iter().map(|boxes| height(boxes, "chat-thought-body-1")).collect();
            assert!(heights.iter().all(|seen| *seen == Some(words)), "step {step}: the words of the thought that the reader opened stand as they were: {heights:?}");
        }
        // And the reader shuts it.
        super::edit_and_revert::click_named(window, cx, "chat-thought-1");
        a_second(window, cx);
        let gone = frames_of(window, cx);
        assert!(gone.contains_key("chat-thought-1") && !gone.contains_key("chat-thought-body-1"), "shut by the reader: {:?}", gone.keys().collect::<Vec<_>>());
        assert!(gone.contains_key("chat-fold-1"), "the thought and the call are one line over two rows: {:?}", gone.keys().collect::<Vec<_>>());
        // The turn ends: the group is shut into its line and takes the thought with it. On the way the thought is never any other height than the line's, and never a body.
        tell(window, cx, &terminal, &view, vec![Event::Done { how: How::Fine, words: "done".into(), secs: 6 }]);
        let end = a_second(window, cx);
        assert!(end.iter().all(|boxes| !boxes.contains_key("chat-thought-body-1")), "no body is drawn at the end of the turn");
        let heights: Vec<Option<f32>> = end.iter().map(|boxes| height(boxes, "chat-thought-1")).collect();
        assert!(heights.iter().all(|seen| seen.is_none() || *seen == Some(rich::TOOL_BOX)), "the thought is its line or it is gone, in every frame: {heights:?}");
        let last = end.last().expect("a second of frames");
        assert!(last.contains_key("chat-fold-1") && !last.contains_key("chat-thought-1"), "after it the line of the group stands and the thought is in it: {:?}", last.keys().collect::<Vec<_>>());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thought_that_nobody_opened_is_one_line_in_every_frame_of_its_end_and_of_the_turns(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![message("think about it"), Event::Started, Event::Thought { text: THIRTY_WORDS.into() }]);
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        let steps = [
            vec![began("t1", "Read src/parser.rs", "read"), ended("t1", "Read src/parser.rs")],
            vec![Event::Said { text: "It stops at the first blank line.".into(), fresh: true }],
            vec![Event::Done { how: How::Fine, words: "done".into(), secs: 6 }],
        ];
        let steps_len = steps.len();
        for (step, events) in steps.into_iter().enumerate() {
            tell(window, cx, &terminal, &view, events);
            let mut frames = vec![boxes_drawn()];
            frames.extend((0..30).map(|_| after(window, cx, 25)));
            // The old fold went 100 ms, held a preview for 430 and went in 40: no frame of the three seconds after each step is any other than
            // the line (a box of the tool's height) with no body under it. MENDED to the new fact (b2494, his A987a): a thought with ONE call after it is a group line, which the end of the turn
            // (the last step) shuts, and the thought goes into it: in the frames of that step the thought is its line or it is gone, never another height, and after them it is gone.
            let lines: Vec<Option<f32>> = frames.iter().map(|boxes| height(boxes, "chat-thought-1")).collect();
            let ends = step + 1 == steps_len;
            assert!(lines.iter().all(|seen| *seen == Some(rich::TOOL_BOX) || (ends && seen.is_none())), "step {step}: the line stays the line of a row: {lines:?}");
            assert!(frames.iter().all(|boxes| !boxes.contains_key("chat-thought-body-1")), "step {step}: no body is drawn under it");
            if ends {
                assert!(lines.last().is_some_and(Option::is_none) && frames.last().is_some_and(|boxes| boxes.contains_key("chat-fold-1")), "the group is shut into its line at the end: {lines:?}");
            }
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_find_reads_the_words_of_a_shut_thought_and_shows_them_while_it_is_the_match(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let said = vec![message("think about it"), Event::Started, Event::Thought { text: THIRTY_WORDS.into() }, Event::Said { text: "Done.".into(), fresh: true }];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let shut = at_rest(window, cx);
        assert!(!shut.contains_key("chat-thought-body-1"), "the words are behind a press");
        let items = terminal.read(cx).chat().unwrap().items.clone();
        view.update(cx, |view, cx| {
            view.find.open(&items);
            view.find.ask(&items, "blank line");
            assert_eq!(view.find.item(), Some(1), "the Find reads the words of the thought that is shut");
            cx.notify();
        });
        a_second(window, cx);
        let found = frames_of(window, cx);
        assert!(found.contains_key("chat-thought-body-1"), "the thought that holds the match shows its words: {:?}", found.keys().collect::<Vec<_>>());
        view.update(cx, |view, cx| {
            view.find.close();
            cx.notify();
        });
        a_second(window, cx);
        let gone = frames_of(window, cx);
        assert!(!gone.contains_key("chat-thought-body-1"), "and shuts them again when the Find is done: {:?}", gone.keys().collect::<Vec<_>>());
    })
    .unwrap();
}

/// Cursor's thinking line has no picture before its words (the brain that stood there was a third mark on a line that already has its chevron), so the words begin where the words of
/// a tool's line begin, and the words of the thought under it stand where those begin. MENDED to the new fact (b2486): the line of a tool has no picture now either (b1809 had mended
/// this pin to the place of the picture and the gap after it, 16 and a step of the ladder, over the padding), so the words of both begin at the padding of the line alone, which is
/// where the words of the prose begin.
#[gpui_kit::test]
fn a_thought_has_no_picture_before_its_words_and_the_words_of_its_body_stand_under_them(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![message("think about it"), Event::Started, Event::Thought { text: THIRTY_WORDS.into() }]);
    cx.update_window(handle, |_, window, cx| {
        let shut = at_rest(window, cx);
        let line = shut["chat-thought-1"];
        let label = *shut.get("chat-thinking-label-1").unwrap_or_else(|| panic!("the words of the line are drawn: {:?}", shut.keys().collect::<Vec<_>>()));
        assert!((label.0 - (line.0 + crate::chat_ui::user_box::OUTDENT)).abs() <= 0.5, "no picture stands before the words, and they begin where a tool's do: the line is at {}, its words at {}", line.0, label.0);
        super::edit_and_revert::click_named(window, cx, "chat-thought-1");
        a_second(window, cx);
        let open = frames_of(window, cx);
        let (label, last) = (open["chat-thinking-label-1"], open["chat-thought-line-1"]);
        assert!((last.0 - label.0).abs() <= 0.5, "the words of the thought stand where the words of its line do: {} and {}", last.0, label.0);
    })
    .unwrap();
}
