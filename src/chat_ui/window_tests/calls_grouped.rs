//! The work of a turn is ONE closed line while the agent works (`build120_thread_calm`, t2; his form `thread_calm`, Q2 A, as T3 Code and Synara group
//! their calls): a run of two or more rows of work with nothing said between is one line of the run's own words (`Explored 40 files`) with its rows
//! shut behind a press, the counts change in place (no row comes or goes as the calls come), nothing folds when the turn ends, and what the agent says
//! between two calls ends a run, so that the next call is a new line. `Every call` (the setting) is the rows of before, folded at the end.

use super::follow_and_line::began;
use super::thought_line::{Drawn, THIRTY_WORDS, a_second, after, at_rest, ended, height, message, row_height, tell};
use super::*;
use crate::chat::How;
use crate::widgets;

/// `count` reads that begin and end, the first of them the `first`th.
fn reads(first: usize, count: usize) -> Vec<Event> {
    (first..first + count)
        .flat_map(|n| [began(&format!("c{n}"), &format!("Read src/file{n}.rs"), "read"), ended(&format!("c{n}"), &format!("Read src/file{n}.rs"))])
        .collect()
}

/// A turn at work: a message, a thought of thirty words, and `count` reads.
fn at_work(count: usize) -> Vec<Event> {
    let mut said = vec![message("read the loader"), Event::Started, Event::Thought { text: THIRTY_WORDS.into() }];
    said.extend(reads(1, count));
    said
}

/// The names that begin with `prefix` in the frame that drew `boxes`.
fn named(boxes: &Drawn, prefix: &str) -> Vec<String> {
    boxes.keys().filter(|name| name.starts_with(prefix)).cloned().collect()
}

/// How many rows of the list stand: those that are not hidden and not inside a run.
fn standing(view: &Entity<ChatView>, cx: &App) -> usize {
    view.read(cx).slots.iter().filter(|slot| !matches!(slot.shown, Shown::Hidden | Shown::Inside(_))).count()
}

/// A turn of the wheel that takes the reader up by `up` points, and a second of frames after it.
fn scroll_up(window: &mut Window, cx: &mut App, up: f32) {
    let wheel = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
        position: gpui_kit::point(px(280.0), px(300.0)),
        delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(up))),
        modifiers: gpui_kit::Modifiers::none(),
        touch_phase: gpui_kit::TouchPhase::Moved,
        source: gpui_kit::ScrollSource::Pointer,
    });
    window.dispatch_event(wheel, cx);
    a_second(window, cx);
}

/// Where the line of the run stands in the frame that drew `boxes`: how far in from the left, how far under the first message of the Thread, and how
/// tall. Not how wide, which is its words, and not how far down the pane, which is where the list is scrolled (the room that the live line keeps at the
/// end moves the whole list).
fn line_place(boxes: &Drawn) -> Option<(f32, f32, f32)> {
    let (line, message) = (boxes.get("chat-fold-1")?, boxes.get("msg-row-0")?);
    Some((line.0, line.1 - message.1, line.3))
}

#[gpui_kit::test]
fn forty_calls_are_one_line_that_counts_forty_and_a_press_opens_forty_rows(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = grouped_window(cx, true, at_work(40));
    cx.update_window(handle, |_, window, cx| {
        let shut = at_rest(window, cx);
        assert!(terminal.read(cx).chat().is_some_and(|log| log.working.is_some()), "the turn is at work");
        // One run: the thought and the forty reads, 41 rows of which the first is the line.
        assert_eq!(view.read(cx).runs_describe(cx), vec!["run 1: Explored 40 files".to_string()], "the count reads forty");
        assert_eq!(view.read(cx).slots[1].shown, Shown::Run(41));
        assert_eq!(height(&shut, "chat-fold-1"), Some(rich::TOOL_BOX), "its line is drawn, as tall as the line of a call: {:?}", shut.keys().collect::<Vec<_>>());
        assert!(named(&shut, "chat-tool-").is_empty() && named(&shut, "chat-thought-").is_empty(), "no row of a call or a thought stands: {:?}", shut.keys().collect::<Vec<_>>());
        // The page holds ONE line: all the rows of the turn together are a gap, the line and the room that the live line keeps.
        let gap = view.read(cx).slots[1].gap;
        let whole: f32 = (1..=41).filter_map(|item| row_height(&view, item, cx)).sum();
        assert!(whole <= gap + rich::TOOL_BOX + crate::chat_ui::live_line::ROOM + 1.0, "forty calls are the height of one line: {whole} over a gap of {gap}");

        // A press opens the rows as they are opened today: the thought and the forty calls.
        super::edit_and_revert::click_named(window, cx, "chat-fold-1");
        a_second(window, cx);
        let open = frames_of(window, cx);
        assert!(named(&open, "chat-tool-").len() >= 10, "the rows of the calls stand under the line: {:?}", open.keys().collect::<Vec<_>>());
        let slots = view.read(cx).slots.clone();
        assert!(slots[2..=41].iter().all(|slot| slot.shown == Shown::Inside(1)), "forty rows are inside the run");
        assert!(view.read(cx).run_open(1, slots[1].shut), "and the press opened it");

        // A second press shuts it again, to one line. The list follows the end of the work, so the line is far above the pane: the reader goes up to it.
        scroll_up(window, cx, 4_000.0);
        super::edit_and_revert::click_named(window, cx, "chat-fold-1");
        a_second(window, cx);
        let again = frames_of(window, cx);
        assert!(named(&again, "chat-tool-").is_empty(), "shut again: {:?}", again.keys().collect::<Vec<_>>());
        assert_eq!(height(&again, "chat-fold-1"), Some(rich::TOOL_BOX));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_line_says_its_new_count_in_place_and_no_row_comes_or_goes_while_the_calls_come(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = grouped_window(cx, true, at_work(1));
    // The window is the one in front, so that what the agent tells while the reader looks is read and no `New` line comes over the run (it comes over
    // the first thing that a reader who was away has not read, and is 28 points of its own).
    super::effort_card_frames::bring_to_front(cx, handle);
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        // The first call makes the run (the thought is the first row of it): the line stands where the thought stood.
        // Mended to the new fact (b3958): the one file that the run read is said by its name, and counted once it is more than one.
        assert_eq!(view.read(cx).runs_describe(cx), vec!["run 1: Explored file1.rs".to_string()]);
        // A second of frames lets the page and the line of the work settle: what is read from here on is what the calls do.
        let settled = a_second(window, cx).pop().expect("a frame");
        let line = line_place(&settled).expect("the line is drawn");
        let rows = standing(&view, cx);
        let mut moved: Vec<String> = Vec::new();
        let mut wrong = 0;
        for n in 2..=12 {
            tell(window, cx, &terminal, &view, reads(n, 1));
            for (at, frame) in a_second(window, cx).iter().enumerate() {
                if line_place(frame) != Some(line) {
                    wrong += 1;
                    if moved.len() < 2 {
                        let slots: Vec<String> = view.read(cx).slots.iter().map(|slot| format!("{:?}/{}/fresh {}", slot.shown, slot.gap, slot.fresh)).collect();
                        let rows: Vec<(usize, f32, f32)> = view.read(cx).spans.borrow().rows().to_vec();
                        let mut named_at: Vec<(&String, f32)> = frame.iter().map(|(name, place)| (name, place.1)).collect();
                        named_at.sort_by(|a, b| a.1.total_cmp(&b.1));
                        moved.push(format!("call {n}, frame {at}: line {:?}, message {:?}, slots {slots:?}, list rows {rows:?}, boxes by y {named_at:?}", frame.get("chat-fold-1"), frame.get("msg-row-0")));
                    }
                }
                assert!(named(frame, "chat-tool-").is_empty(), "call {n}: no row of a call comes");
            }
            assert_eq!(view.read(cx).runs_describe(cx), vec![format!("run 1: Explored {n} files")], "the count is {n}");
            assert_eq!(standing(&view, cx), rows, "call {n}: no row came and none went");
        }
        let mut settled_at: Vec<(&String, f32)> = settled.iter().map(|(name, place)| (name, place.1)).collect();
        settled_at.sort_by(|a, b| a.1.total_cmp(&b.1));
        assert!(
            wrong == 0,
            "the line is where it was, as tall as it was ({line:?}; it was {:?} with the message at {:?}, boxes by y {settled_at:?}), and in {wrong} frames it was not: {moved:?}",
            settled.get("chat-fold-1"),
            settled.get("msg-row-0")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_end_of_the_turn_folds_nothing_and_the_line_stands_in_every_frame_of_it(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = grouped_window(cx, true, at_work(40));
    cx.update_window(handle, |_, window, cx| {
        let working = at_rest(window, cx);
        let line = working.get("chat-fold-1").copied().expect("the line is drawn");
        let said = view.read(cx).runs_describe(cx);
        assert!(view.read(cx).slots[1].shut, "the run is shut from the first, and not only when the turn is over");
        // The answer, and then the end of the turn.
        let steps = [
            vec![Event::Said { text: "Read forty files.".into(), fresh: true }],
            vec![Event::Done { how: How::Fine, words: "done".into(), secs: 9 }],
        ];
        // MENDED to the new fact (b2489): the verb of the line turns from `Exploring` to `Explored` in place when the agent says what it found (the batch is over), so the line is
        // a letter narrower from then on. Where it is and how high it is stand in every frame, and its width is that of the past verb in every frame after the verb turned.
        let mut settled_width = None;
        for (step, events) in steps.into_iter().enumerate() {
            tell(window, cx, &terminal, &view, events);
            let mut frames = vec![boxes_drawn()];
            frames.extend((0..30).map(|_| after(window, cx, 25)));
            for (frame, boxes) in frames.iter().enumerate() {
                let now = boxes.get("chat-fold-1").copied().expect("the line is drawn");
                assert_eq!((now.0, now.1, now.3), (line.0, line.1, line.3), "step {step}, frame {frame}: the line did not move or change its height");
                assert_eq!(now.2, *settled_width.get_or_insert(now.2), "step {step}, frame {frame}: the line has the width of the past verb in every frame from the first");
                assert!(named(boxes, "chat-tool-").is_empty(), "step {step}, frame {frame}: no row comes out of the line");
            }
        }
        assert_eq!(view.read(cx).runs_describe(cx), said, "the line says what it said: no `Worked for` comes in at the end");
        assert_eq!(view.read(cx).slots[1].worked, None);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_reader_who_opened_the_line_has_it_open_after_the_end_of_the_turn_until_he_shuts_it(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = grouped_window(cx, true, at_work(12));
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        super::edit_and_revert::click_named(window, cx, "chat-fold-1");
        a_second(window, cx);
        let before = named(&frames_of(window, cx), "chat-tool-");
        assert!(before.len() >= 8, "twelve rows stand: {before:?}");
        let steps = [
            vec![Event::Said { text: "Read twelve files.".into(), fresh: true }],
            vec![Event::Done { how: How::Fine, words: "done".into(), secs: 4 }],
        ];
        for events in steps {
            tell(window, cx, &terminal, &view, events);
            for boxes in a_second(window, cx) {
                // The pane draws the rows that are in sight, and the answer and the end of the turn take a place under them: what counts is that the rows
                // stand, in every frame, and that the run is open.
                assert!(named(&boxes, "chat-tool-").len() >= 8, "the rows that the reader opened stand: {:?}", boxes.keys().collect::<Vec<_>>());
            }
            let slots = view.read(cx).slots.clone();
            assert!(view.read(cx).run_open(1, slots[1].shut), "the run stays open");
            assert!(slots[2..=13].iter().all(|slot| slot.shown == Shown::Inside(1)), "with its twelve rows inside it");
        }
        super::edit_and_revert::click_named(window, cx, "chat-fold-1");
        a_second(window, cx);
        assert!(named(&frames_of(window, cx), "chat-tool-").is_empty(), "he shut it, and it is shut");
    })
    .unwrap();
}

#[gpui_kit::test]
fn what_the_agent_says_between_two_calls_ends_a_run_and_the_next_call_is_a_new_line(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let mut said = vec![message("read the loader"), Event::Started];
    said.extend(reads(1, 3));
    said.push(Event::Said { text: "I looked at the first three.".into(), fresh: true });
    said.extend(reads(4, 5));
    let (_guard, handle, terminal, view) = grouped_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let working = at_rest(window, cx);
        assert_eq!(view.read(cx).runs_describe(cx), vec!["run 1: Explored 3 files".to_string(), "run 5: Explored 5 files".to_string()]);
        assert!(working.contains_key("chat-fold-1") && working.contains_key("chat-fold-5"), "two lines: {:?}", working.keys().collect::<Vec<_>>());
        assert!(working.contains_key("chat-said-4"), "and what was said between them: {:?}", working.keys().collect::<Vec<_>>());
        // The end of the turn takes none of it in: the words stay where they were said, and so do the two lines.
        tell(window, cx, &terminal, &view, vec![Event::Said { text: "That is all of it.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 3 }]);
        a_second(window, cx);
        let over = frames_of(window, cx);
        assert!(over.contains_key("chat-fold-1") && over.contains_key("chat-fold-5") && over.contains_key("chat-said-4"), "{:?}", over.keys().collect::<Vec<_>>());
        assert_eq!(view.read(cx).runs_describe(cx).len(), 2, "still two lines, and no `Worked for` over them");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thought_that_is_alone_stands_as_its_row_with_its_one_line(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = grouped_window(cx, true, vec![message("think"), Event::Started, Event::Thought { text: THIRTY_WORDS.into() }]);
    cx.update_window(handle, |_, window, cx| {
        let alone = at_rest(window, cx);
        assert_eq!(view.read(cx).slots[1].shown, Shown::Plain, "a thought that is alone is a row: the one line `Thinking`");
        assert!(alone.contains_key("chat-thought-1") && !alone.contains_key("chat-fold-1"), "{:?}", alone.keys().collect::<Vec<_>>());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_call_that_is_alone_stands_as_its_row(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = grouped_window(cx, true, vec![message("read"), Event::Started, began("a", "Read a.rs", "read"), ended("a", "Read a.rs")]);
    cx.update_window(handle, |_, window, cx| {
        let alone = at_rest(window, cx);
        assert_eq!(view.read(cx).slots[1].shown, Shown::Plain, "a call that is alone is a row");
        assert!(alone.contains_key("chat-tool-1") && !alone.contains_key("chat-fold-1"), "{:?}", alone.keys().collect::<Vec<_>>());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thought_and_one_call_are_two_rows_of_work_and_so_one_line(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = grouped_window(cx, true, at_work(1));
    cx.update_window(handle, |_, window, cx| {
        let two = at_rest(window, cx);
        assert_eq!(view.read(cx).slots[1].shown, Shown::Run(2), "a thought and one call are two rows of work: one line");
        assert!(two.contains_key("chat-fold-1") && !two.contains_key("chat-thought-1") && !two.contains_key("chat-tool-2"), "{:?}", two.keys().collect::<Vec<_>>());
    })
    .unwrap();
}

#[gpui_kit::test]
fn every_call_keeps_the_rows_of_today_under_their_line_and_folds_them_at_the_end(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    // `chat_window` is the Thread as it was set before the choice was made: every call a row.
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work(12));
    cx.update_window(handle, |_, window, cx| {
        let working = at_rest(window, cx);
        assert!(named(&working, "chat-tool-").len() >= 8, "the rows stand while the turn goes on: {:?}", working.keys().collect::<Vec<_>>());
        assert!(!view.read(cx).slots[1].shut, "and the run is open");
        tell(window, cx, &terminal, &view, vec![Event::Said { text: "Read twelve files.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 4 }]);
        a_second(window, cx);
        a_second(window, cx);
        let over = frames_of(window, cx);
        assert!(named(&over, "chat-tool-").is_empty() && over.contains_key("chat-fold-1"), "the turn is over: they are folded: {:?}", over.keys().collect::<Vec<_>>());
        assert!(view.read(cx).slots[1].shut && view.read(cx).slots[1].worked.is_some(), "into the line that says how long the turn took");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_choice_is_taken_up_by_a_thread_that_is_open_and_the_list_stays_where_the_reader_is(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work(12));
    cx.update_window(handle, |_, window, cx| {
        let every = at_rest(window, cx);
        assert!(named(&every, "chat-tool-").len() >= 8);
        view.update(cx, |view, cx| view.set_calls(crate::config::ThreadCalls::Grouped, cx));
        a_second(window, cx);
        let grouped = frames_of(window, cx);
        assert!(named(&grouped, "chat-tool-").is_empty() && height(&grouped, "chat-fold-1") == Some(rich::TOOL_BOX), "one line: {:?}", grouped.keys().collect::<Vec<_>>());
        view.update(cx, |view, cx| view.set_calls(crate::config::ThreadCalls::Every, cx));
        a_second(window, cx);
        assert!(named(&frames_of(window, cx), "chat-tool-").len() >= 8, "and the rows come back as they were");
    })
    .unwrap();
}
