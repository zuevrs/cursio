//! The Thread's hold on its end in the ways that bb mended in three days and that nothing here read (b447; its rows #6253, #6488, #6405 and
//! #6434): a call's row that is shut within a few points of the end while the agent goes on writing, a bar that comes over the field, and a Thread
//! that stands at its end and is left alone for some seconds. What each test reads is what a person sees: the boxes that the probe names, how far the
//! end of the last row is below the list (`Spans::end_of`) and whether the list follows its end. The motion clock is the test's own, moved by hand,
//! and the window is brought to front as a script says `active yes`, so that news is not a New line that moves the rows by 28 points.

use super::follow_and_line::{Boxes, began, hear, pass, thread_at_work};
use super::*;
use crate::acp::plan::{AgentStatus, Glance, Subagent};
use crate::chat::{Detail, Event, Goal, How};
use std::collections::BTreeMap;
use std::time::Duration;

const WIDTH: f32 = 860.0;

/// A moment of both clocks that the Thread reads: the motion clock of the widgets, and the executor's, which paces the words of an answer.
pub(super) fn moment(cx: &mut TestAppContext, ms: u64) {
    pass(ms);
    cx.executor().advance_clock(Duration::from_millis(ms));
    cx.run_until_parked();
}

/// The window `height` points tall, drawn for four frames: the boxes of the last, after the probes forgot what the first three named. The window is
/// resized only where it is not that size already (a resize that changes nothing still lays the Thread out again, and a reader who had gone up is not
/// where he was).
pub(super) fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, height: f32) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        if window.viewport_size() != gpui_kit::size(px(WIDTH), px(height)) {
            window.resize(gpui_kit::size(px(WIDTH), px(height)));
            window.bounds_changed(cx);
        }
        for _ in 0..3 {
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        }
        crate::probe::forget();
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        boxes_drawn()
    })
    .expect("the window is open")
}

/// One more frame, and the boxes as they stand after it (nothing is forgotten, so a box that was not drawn keeps its last place).
pub(super) fn frame(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        boxes_drawn()
    })
    .expect("the window is open")
}

/// A turn of the wheel over the left of the Thread's list near its top, where older rows stand and no card has a scroll of its own, `by` points: positive
/// takes the reader up.
fn wheel(cx: &mut TestAppContext, handle: AnyWindowHandle, boxes: &Boxes, by: f32) {
    let list = boxes["chat-transcript"];
    cx.update_window(handle, |_, window, cx| {
        let event = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
            position: gpui_kit::point(px(list.0 + 8.0), px(list.1 + 40.0)),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(by))),
            modifiers: gpui_kit::Modifiers::none(),
            touch_phase: gpui_kit::TouchPhase::Moved,
            source: gpui_kit::ScrollSource::Pointer,
        });
        window.dispatch_event(event, cx);
    })
    .unwrap();
}

/// How far the end of the last row is below the bottom of the list, as the last frame drew it: none when the end is in view, and a number that no
/// frame has is the end that was not drawn at all.
fn below(cx: &mut TestAppContext, view: &Entity<ChatView>) -> f32 {
    cx.update(|cx| {
        let this = view.read(cx);
        let last = this.terminal.read(cx).chat().expect("a conversation").items.len() - 1;
        this.spans.borrow().end_of(last).map_or(f32::MAX, |(below, _)| below)
    })
}

/// Whether the list goes with its end as it grows.
fn follows(cx: &mut TestAppContext, view: &Entity<ChatView>) -> bool {
    cx.update(|cx| view.read(cx).list.read(cx).is_following_tail())
}

/// What a person sees move: the rows of the Thread, its line and the field, each by its top and its height.
fn seen(boxes: &Boxes) -> BTreeMap<String, (f32, f32)> {
    let starts = ["msg-box-", "chat-said-", "chat-tool-", "chat-fold-", "chat-footer-", "chat-live-line", "chat-input"];
    boxes.iter().filter(|(name, _)| starts.iter().any(|start| name.starts_with(start))).map(|(name, placed)| (name.clone(), (placed.1, placed.3))).collect()
}

/// What of the rows that both frames have is not where it was (or not as high) to within half a point.
pub(super) fn moved(before: &Boxes, after: &Boxes) -> Vec<String> {
    let (was, now) = (seen(before), seen(after));
    now.iter()
        .filter_map(|(name, (top, height))| {
            let (old_top, old_height) = *was.get(name)?;
            ((old_top - top).abs() > 0.5 || (old_height - height).abs() > 0.5).then(|| format!("{name}: top {old_top:.1} -> {top:.1}, height {old_height:.1} -> {height:.1}"))
        })
        .collect()
}

// ---- a call that is shut within a few points of the end (#6253) ----

/// The Thread of `thread_at_work`, then a call that printed twelve lines and the first words of the answer, the list following its end with the
/// call's row some way above it, in a window `height` points tall, and `more` paragraphs after the first words of the answer. The item of the call.
fn a_call_above_the_end(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, height: f32, more: usize) -> usize {
    frames(cx, handle, view, height);
    moment(cx, 300);
    frames(cx, handle, view, height);
    moment(cx, 700);
    frames(cx, handle, view, height);
    let output = (1..=12).map(|n| format!("test line {n} ... ok")).collect::<Vec<_>>().join("\n");
    let mut told = vec![
        began("t1", "cargo test", "execute"),
        Event::ToolEnded { id: "t1".into(), title: "cargo test".into(), ok: true, details: vec![Detail::Output(output)], stopped: false },
        Event::Said { text: "The tests pass. ".into(), fresh: true },
    ];
    told.extend((0..more).map(|n| Event::Said { text: format!("\n\nPart {n} of what it found, which is a line or two long when it is set in this pane, as it is said. "), fresh: false }));
    hear(cx, handle, terminal, view, told);
    moment(cx, 600);
    let boxes = frames(cx, handle, view, height);
    boxes.keys().filter_map(|name| name.strip_prefix("chat-tool-")?.parse::<usize>().ok()).max().expect("the call is drawn")
}

/// A press on the head of the call `ix`, and the time that its card takes to open or to shut.
fn press_the_call(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, ix: usize, height: f32) -> Boxes {
    eprintln!("fix149 b447 press: before the click {}", reading(cx, view));
    cx.update_window(handle, |_, window, cx| edit_and_revert::click_named(window, cx, &format!("chat-tool-{ix}"))).unwrap();
    eprintln!("fix149 b447 press: right after the click {}", reading(cx, view));
    moment(cx, 600);
    frames(cx, handle, view, height)
}

/// What the Thread knows of where the reader is, as the press on a row reads it (`near_end`): whether he is near the end, how far below the bottom of the
/// list the last row ends (less than nothing where there is room under it), the room of the rest, whether a page owns the end and whether the list follows.
fn reading(cx: &mut TestAppContext, view: &Entity<ChatView>) -> String {
    cx.update(|cx| {
        let this = view.read(cx);
        let last = crate::chat_ui::list_slots::last_drawn(&this.slots);
        format!(
            "near {}, gap {:?}, room {:.1}, page owns the end {}, follows {}",
            this.near_the_end(cx),
            last.and_then(|last| this.spans.borrow().end_gap(last)),
            this.rest.marks.room_to(),
            this.rest.page.owns_the_end(),
            this.list.read(cx).is_following_tail()
        )
    })
}

/// How far the end of the last row is above the bottom of the list, in the boxes of the last frame: the same number in every frame in which the list stands at
/// its end and the line under the row is as it was, and less where the reader is up (the rows stand lower, and the end of the list is not in the bottom).
fn slack(cx: &mut TestAppContext, view: &Entity<ChatView>, boxes: &Boxes) -> f32 {
    let list = boxes["chat-transcript"];
    cx.update(|cx| {
        let this = view.read(cx);
        let last = this.terminal.read(cx).chat().expect("a conversation").items.len() - 1;
        let (_, bottom) = this.spans.borrow().span_of(last).expect("the last row is drawn");
        list.1 + list.3 - bottom
    })
}

/// The agent writes on after the call was shut: after each piece, a quarter of a second after it and again when everything has settled, the list is following its
/// end, and once it has settled the end of the last row stands where it stood before the call was opened (`rest`). What is not so is told in words, all of it:
/// a test that stops at the first thing that is wrong learns one thing for each run.
fn the_answer_goes_on(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, rest: f32, height: f32, why: &str) -> Vec<String> {
    let mut problems = Vec::new();
    for n in 0..6 {
        hear(cx, handle, terminal, view, vec![Event::Said { text: format!("\n\nParagraph {n} of the answer, which is a line or two long when it is set in this pane, as it is said. "), fresh: false }]);
        moment(cx, 250);
        let soon = frames(cx, handle, view, height);
        eprintln!("fix149 b447 {why}: piece {n}, 250 ms on: follows {}, slack {:.1} (at rest before the call {rest:.1}), below {:.1}", follows(cx, view), slack(cx, view, &soon), below(cx, view));
        if !follows(cx, view) {
            problems.push(format!("{why}: the list does not follow its end 250 ms after piece {n} of the answer"));
        }
        moment(cx, 700);
        let settled = frames(cx, handle, view, height);
        let now = slack(cx, view, &settled);
        eprintln!("fix149 b447 {why}: piece {n}, settled: follows {}, slack {now:.1}, below {:.1}", follows(cx, view), below(cx, view));
        if !follows(cx, view) {
            problems.push(format!("{why}: the list does not follow its end after piece {n} of the answer has settled"));
        }
        // In a tall pane the room under the end is the rest's to move as the answer grows (`rest`), so only where the pane is not tall is the end where it was.
        if height < crate::chat_ui::rest::TALL && (now - rest).abs() > 1.5 {
            problems.push(format!("{why}: after piece {n} the end of the last row is {now} points above the bottom of the list, and it was {rest} before the call was opened"));
        }
    }
    problems
}

/// The call is opened, the reader goes down to the end of what it shows and (where `up` is more than nothing) turns the wheel up by that many points over the older rows, so that the end is a
/// little way off, the call is shut, and the agent goes on writing, all in a window `height` points tall. What the wheel moved, and whether the list follows its end, is told after each step.
fn shut_the_call_then_the_answer_goes_on(cx: &mut TestAppContext, up: f32, height: f32) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, thread_at_work(8));
    effort_card_frames::bring_to_front(cx, handle);
    let ix = a_call_above_the_end(cx, handle, &terminal, &view, height, 0);
    let before = frames(cx, handle, &view, height);
    let rest = slack(cx, &view, &before);
    assert!(follows(cx, &view), "the list follows its end before the call is opened");
    let head = before[&format!("chat-tool-{ix}")];
    let open = press_the_call(cx, handle, &view, ix, height);
    assert!(open.contains_key(&format!("chat-tool-body-{ix}")), "the press opened the call: {:?}", open.keys().collect::<Vec<_>>());
    // MENDED to the new fact (the press on a row keeps that row where it is, `MessageScrollerState::press`): the list used to follow its end while the call was open, and the press carried the head of
    // the call up by what it opened. Now the press lets go of the end, the head stands where it stood and the call grows below it; the reader goes down to the end of it, where the list follows
    // again, and what is read from there on is what this test was always about. Where the pane is tall the room under the last row may take the card in, so the end may stay in sight and the
    // list may take it again at once: only a pane that is not tall says that the press let go (`scroller/press_tests.rs` says the rest of it).
    if height < crate::chat_ui::rest::TALL {
        assert!(!follows(cx, &view), "the press let the list go of its end: the call grows below its head");
        let now = open[&format!("chat-tool-{ix}")];
        assert!((now.1 - head.1).abs() <= 0.5, "the head of the call stood {} points from the top of the window and now stands {}", head.1, now.1);
    }
    cx.update(|cx| view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_end(cx))));
    let open = frames(cx, handle, &view, height);
    assert!(follows(cx, &view), "the list follows its end once the reader has gone to it, with the call open");
    let mut problems = Vec::new();
    if up > 0.0 {
        wheel(cx, handle, &open, up);
        let moved_up = frames(cx, handle, &view, height);
        let went = rows_went_down(&open, &moved_up);
        let off = below(cx, &view);
        eprintln!("fix149 b447 up {up}: at rest {rest:.1}; after the wheel the rows went down by {went:?}, follows {}, slack {:.1}, below {off:.1}", follows(cx, &view), slack(cx, &view, &moved_up));
        assert!(!follows(cx, &view), "the wheel took the list off its end");
        // What the wheel moves is the room under the last row as much as the rows (the line of the agent at work goes when the reader is up), so the rows may go down by more
        // than the wheel turned; what the test is about is a reader who is no more than 25 points from the end.
        if !went.is_some_and(|by| by >= up - 1.0) {
            problems.push(format!("the wheel turned {up} points and the rows went down by {went:?}: the reader did not go up"));
        }
        if off > 25.0 {
            problems.push(format!("the end of the last row is {off} points below the list after the wheel: further from the end than the 25 points that this test is about"));
        }
    }
    let shut = press_the_call(cx, handle, &view, ix, height);
    assert!(!shut.contains_key(&format!("chat-tool-body-{ix}")), "the second press shut the call");
    let shut_rest = slack(cx, &view, &shut);
    eprintln!("fix149 b447 up {up}: call shut, follows {}, slack {shut_rest:.1} (at rest before the call {rest:.1}), below {:.1}", follows(cx, &view), below(cx, &view));
    if !follows(cx, &view) {
        problems.push("the list does not follow its end once the shut call has left it at the end".to_string());
    }
    if height < crate::chat_ui::rest::TALL && (shut_rest - rest).abs() > 1.5 {
        problems.push(format!("the end of the last row is {shut_rest} points above the bottom of the list when the call is shut, and it was {rest} before it was opened"));
    }
    problems.extend(the_answer_goes_on(cx, handle, &terminal, &view, rest, height, &format!("after the call was shut (the reader {up} points up)")));
    assert!(problems.is_empty(), "{problems:#?}");
}

#[gpui_kit::test]
fn collapse_near_the_end_then_stream_keeps_following(cx: &mut TestAppContext) {
    shut_the_call_then_the_answer_goes_on(cx, 12.0, 560.0);
}

#[gpui_kit::test]
fn collapse_at_the_end_then_stream_keeps_following(cx: &mut TestAppContext) {
    shut_the_call_then_the_answer_goes_on(cx, 0.0, 560.0);
}

#[gpui_kit::test]
fn collapse_near_the_end_in_a_tall_pane_then_stream_keeps_following(cx: &mut TestAppContext) {
    shut_the_call_then_the_answer_goes_on(cx, 12.0, 820.0);
}

/// The press that OPENS a call is the same case from the other side: a reader a few points from the end who opens a row is at the end for it, as one who
/// followed the end all the time, and the answer that goes on is followed.
#[gpui_kit::test]
fn open_near_the_end_then_stream_keeps_following(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, thread_at_work(8));
    effort_card_frames::bring_to_front(cx, handle);
    let ix = a_call_above_the_end(cx, handle, &terminal, &view, 560.0, 0);
    let before = frames(cx, handle, &view, 560.0);
    let rest = slack(cx, &view, &before);
    assert!(follows(cx, &view), "the list follows its end before the call is opened");
    wheel(cx, handle, &before, 12.0);
    let moved_up = frames(cx, handle, &view, 560.0);
    let off = below(cx, &view);
    eprintln!("fix149 b447 open: at rest {rest:.1}; after the wheel follows {}, slack {:.1}, below {off:.1}", follows(cx, &view), slack(cx, &view, &moved_up));
    assert!(!follows(cx, &view), "the wheel took the list off its end");
    let mut problems = Vec::new();
    if off > 25.0 {
        problems.push(format!("the end of the last row is {off} points below the list after the wheel: further from the end than the 25 points that this test is about"));
    }
    let open = press_the_call(cx, handle, &view, ix, 560.0);
    assert!(open.contains_key(&format!("chat-tool-body-{ix}")), "the press opened the call: {:?}", open.keys().collect::<Vec<_>>());
    let open_rest = slack(cx, &view, &open);
    eprintln!("fix149 b447 open: call open, follows {}, slack {open_rest:.1} (at rest before the call {rest:.1}), below {:.1}", follows(cx, &view), below(cx, &view));
    if !follows(cx, &view) {
        problems.push("the list does not follow its end once the call is open".to_string());
    }
    problems.extend(the_answer_goes_on(cx, handle, &terminal, &view, rest, 560.0, "after the call was opened (the reader 12 points up)"));
    assert!(problems.is_empty(), "{problems:#?}");
}

/// A reader who is further from the end than that (a hundred points up) and opens a row is where he was: the press takes nothing back, the head of the call
/// stays where it is, and the list does not follow the end that is now further away.
#[gpui_kit::test]
fn open_far_from_the_end_leaves_the_reader_where_he_is(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, thread_at_work(8));
    effort_card_frames::bring_to_front(cx, handle);
    let ix = a_call_above_the_end(cx, handle, &terminal, &view, 560.0, 3);
    let before = frames(cx, handle, &view, 560.0);
    wheel(cx, handle, &before, 100.0);
    let moved_up = frames(cx, handle, &view, 560.0);
    let off = below(cx, &view);
    eprintln!("fix149 b447 far: after the wheel follows {}, below {off:.1}, the head of the call at {:?}", follows(cx, &view), moved_up.get(&format!("chat-tool-{ix}")));
    assert!(!follows(cx, &view), "the wheel took the list off its end");
    assert!(off > 25.0, "the end of the last row is {off} points below the list: not further than the 25 points that this test is about");
    let head = *moved_up.get(&format!("chat-tool-{ix}")).expect("the head of the call is in view, to be pressed");
    let open = press_the_call(cx, handle, &view, ix, 560.0);
    assert!(open.contains_key(&format!("chat-tool-body-{ix}")), "the press opened the call: {:?}", open.keys().collect::<Vec<_>>());
    assert!(!follows(cx, &view), "a reader who is {off} points from the end is not taken to it by a press on a row");
    let now = open[&format!("chat-tool-{ix}")];
    assert!((now.1 - head.1).abs() <= 0.5, "the head of the call stood {} points from the top of the window and now stands {}", head.1, now.1);
}

// ---- a bar that comes over the field (#6488) ----

pub(super) fn the_goal() -> Event {
    Event::Goal {
        goal: Some(Goal {
            id: "g-1".into(),
            objective: "Make the build green".into(),
            status: "active".into(),
            tokens_used: Some(12_400),
            token_budget: Some(50_000),
            time_used_seconds: Some(80),
            time_budget_seconds: None,
            actions: None,
        }),
    }
}

pub(super) fn a_subagent() -> Event {
    Event::Subagents {
        items: vec![Subagent {
            id: "sub-1".into(),
            index: 0,
            agent: "explore".into(),
            source: "bundled".into(),
            description: "Read the parser".into(),
            status: AgentStatus::Running,
            task: "look".into(),
            assignment: String::new(),
            session_file: None,
            parent_call: None,
            detached: false,
            glance: Some(Glance { tool_count: 2, tokens: 900, millis: 600, tool: None, intent: None, ..Default::default() }),
            ..Subagent::default()
        }],
    }
}

pub(super) fn a_waiting_message() -> Event {
    Event::User { text: "and then run the unit tests".into(), queued: true, files: Vec::new() }
}

/// A Thread at work in a pane `height` points tall, at rest at its end; then `bar` is told. The rows before it, in the frame in which it came, in the frame
/// after that and when it has settled.
pub(super) fn a_bar_comes(cx: &mut TestAppContext, height: f32, bar: Vec<Event>) -> [Boxes; 4] {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, thread_at_work(10));
    effort_card_frames::bring_to_front(cx, handle);
    frames(cx, handle, &view, height);
    moment(cx, 300);
    frames(cx, handle, &view, height);
    moment(cx, 700);
    let before = frames(cx, handle, &view, height);
    let first = hear(cx, handle, &terminal, &view, bar);
    let second = frame(cx, handle, &view);
    moment(cx, 600);
    let settled = frames(cx, handle, &view, height);
    [before, first, second, settled]
}

/// How far every row that moved from `before` to `after` moved, upwards, when they all moved by the same: none where no row moved or they did not
/// move alike.
pub(super) fn lifted(before: &Boxes, after: &Boxes) -> Option<f32> {
    let (was, now) = (seen(before), seen(after));
    let by: Vec<f32> = now.iter().filter_map(|(name, (top, _))| Some(was.get(name)?.0 - top)).filter(|by| by.abs() > 0.5).collect();
    let first = *by.first()?;
    by.iter().all(|by| (by - first).abs() <= 0.5).then_some(first)
}

/// How far the rows of the messages and of the answers that both frames draw went down from `before` to `after`, when they all went by the same (the line under
/// the last row and the field are not rows of the list): none where none moved or they did not move alike.
fn rows_went_down(before: &Boxes, after: &Boxes) -> Option<f32> {
    let (was, now) = (seen(before), seen(after));
    let by: Vec<f32> = now
        .iter()
        .filter(|(name, _)| name.starts_with("msg-box-") || name.starts_with("chat-said-"))
        .filter_map(|(name, (top, _))| Some(top - was.get(name)?.0))
        .collect();
    let first = *by.first()?;
    by.iter().all(|by| (by - first).abs() <= 0.5).then_some(first)
}

/// What a bar that comes over the field does to the rows. Since build125 the bar is a chip of the row (the goal, the agents and the queue are chips of it), and
/// `bar` is the name of the chip that the thing is told by. Since fix206 (the owner's way A of 2026-11-05) the row is ONE line that stands on the card's top edge,
/// half over it, out of the flow (`foot_chips`), so a bar takes no room from the box of the list and no row moves: not in the frame in which the bar comes, not in
/// the one after it and not once a moment has passed, in a tall pane and in a pane that is not tall. (b447 pinned the old fact: the bar took its height from the
/// box of the list, the list is at its end, so the rows rose by the bar's height in the frame in which it came, all alike, and in a tall pane the rest room took
/// the height back from under them over the next moments and the rows sank to where they were. The owner chose way B for it in b488, fix153 t4: the room under
/// the end gave the height up, and a pane without room lifted the rows in a glide of `Tempo::LEAVE`; this pin is mended to the new fact, which has no lift to take
/// frame by frame.) `bar_stands.rs` takes the pane that is not tall frame by frame.
fn a_bar_comes_and_no_row_moves(frames: &[Boxes; 4], bar: &str) {
    let [before, first, second, settled] = frames;
    assert!(first.contains_key(bar), "{bar} is drawn in the first frame: {:?}", first.keys().filter(|name| name.starts_with("chat-") || name.starts_with("plan")).collect::<Vec<_>>());
    // The bar is a chip on the card's top edge, half over it. Mended to the newest fact (build326, his A948e of 2026-11-17): it is a chip in the strip that stands ON the card's
    // top edge, in the middle of it.
    let (chip, card) = (settled[bar], settled["chat-field"]);
    assert!((chip.1 + chip.3 / 2.0 - super::files_strip_docked::strip_middle(card)).abs() <= 1.0, "{bar} stands in the strip on the card's top edge: {chip:?} on {card:?}");
    assert_eq!(before["chat-transcript"], settled["chat-transcript"], "the bar took room from the list: {:?} then {:?}", before["chat-transcript"], settled["chat-transcript"]);
    assert_eq!(moved(before, first), Vec::<String>::new(), "a row moved in the frame in which {bar} came");
    assert_eq!(moved(first, second), Vec::<String>::new(), "a row moved in the frame after the one in which {bar} came");
    assert_eq!(moved(before, settled), Vec::<String>::new(), "the rows are where they were once the bar has come and a moment has passed");
    assert_eq!(lifted(before, settled), None, "no row rose for the bar");
}

#[gpui_kit::test]
fn a_bar_over_the_field_moves_no_row_in_a_pane_that_is_not_tall(cx: &mut TestAppContext) {
    a_bar_comes_and_no_row_moves(&a_bar_comes(cx, 560.0, vec![the_goal()]), "chat-foot-chip-plan");
}

#[gpui_kit::test]
fn a_bar_over_the_field_moves_no_row_in_a_tall_pane(cx: &mut TestAppContext) {
    a_bar_comes_and_no_row_moves(&a_bar_comes(cx, 900.0, vec![the_goal()]), "chat-foot-chip-plan");
}

#[gpui_kit::test]
fn a_roster_over_the_field_moves_no_row_in_a_tall_pane(cx: &mut TestAppContext) {
    a_bar_comes_and_no_row_moves(&a_bar_comes(cx, 900.0, vec![a_subagent()]), "chat-foot-chip-agents");
}

#[gpui_kit::test]
fn a_waiting_message_over_the_field_moves_no_row_in_a_tall_pane(cx: &mut TestAppContext) {
    a_bar_comes_and_no_row_moves(&a_bar_comes(cx, 900.0, vec![a_waiting_message()]), "chat-foot-chip-queue");
}

// ---- a Thread at its end that is left alone (#6405, #6434) ----

/// The Thread that `said` makes, at its end and brought to front, left alone for `seconds` of both clocks, a frame in every quarter of a second:
/// each frame has its rows where the first settled frame had them, the end of the last row in view and the list following it.
fn left_alone(cx: &mut TestAppContext, said: Vec<Event>, height: f32, seconds: u64) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    effort_card_frames::bring_to_front(cx, handle);
    frames(cx, handle, &view, height);
    moment(cx, 300);
    frames(cx, handle, &view, height);
    moment(cx, 700);
    let base = frames(cx, handle, &view, height);
    assert!(follows(cx, &view) && below(cx, &view) < 0.5, "the Thread stands at its end before it is left alone");
    assert!(base.contains_key("chat-input"), "the field is drawn");
    for step in 1..=seconds * 4 {
        moment(cx, 250);
        let now = frame(cx, handle, &view);
        assert_eq!(moved(&base, &now), Vec::<String>::new(), "something moved {} ms into the quiet", step * 250);
        assert!(!cx.update(|cx| view.read(cx).list.read(cx).is_scrolled_up()), "the list came loose from its end {} ms into the quiet", step * 250);
        assert!(below(cx, &view) < 0.5, "the end of the last row is {} points below the list {} ms into the quiet", below(cx, &view), step * 250);
        assert!(follows(cx, &view), "the list stopped following its end {} ms into the quiet", step * 250);
    }
}

/// `thread_at_work` with the turn finished: a last answer and its end.
fn at_rest(turns: usize) -> Vec<Event> {
    let mut told = thread_at_work(turns);
    told.push(Event::Said { text: "That is done, and here is how it went, in a paragraph that is a line or two long.".into(), fresh: true });
    told.push(Event::Done { how: How::Fine, words: "done".into(), secs: 4 });
    told
}

#[gpui_kit::test]
fn a_thread_at_the_end_stays_at_the_end_through_idle_frames(cx: &mut TestAppContext) {
    left_alone(cx, at_rest(10), 560.0, 12);
}

#[gpui_kit::test]
fn a_thread_at_the_end_stays_at_the_end_through_idle_frames_in_a_tall_pane(cx: &mut TestAppContext) {
    left_alone(cx, at_rest(10), 900.0, 12);
}

#[gpui_kit::test]
fn a_thread_at_work_stays_at_the_end_through_idle_frames(cx: &mut TestAppContext) {
    let mut said = thread_at_work(10);
    said.push(Event::Said { text: "Looking at it now, which takes a moment.".into(), fresh: true });
    left_alone(cx, said, 560.0, 12);
}
