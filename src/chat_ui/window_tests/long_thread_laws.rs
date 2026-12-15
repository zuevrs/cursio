//! What one more row or one more word costs the Thread, said as a law of counts: it is the same in a Thread of any length. The work is counted in requests and bytes that it makes of the
//! allocator (`testkit::alloc`), so a law holds on every machine and in every run, and nothing here says how anything looks. A cost that grows with the turns before the last is a cost of how
//! long the Thread is, and a Thread that is lived in for a day is long.

use super::follow_and_line::{began, hear};
use super::long_thread_counts::{Cost, Line, STREAM, Watch, measure, run_long_turn};
use super::long_thread_tests::*;
use super::scroll_scan::*;
use super::*;
use crate::chat::Item;
use crate::chat_tools::Tree;
use crate::chat_ui::list_slots::Slot;
use crate::config::HideCalls;
use crate::testkit::alloc::{Phase, asked_in};

/// Where each turn of `items` begins.
fn turn_starts(items: &[Item]) -> Vec<usize> {
    items.iter().enumerate().filter(|(_, item)| matches!(item, Item::User { queued: false, .. })).map(|(at, _)| at).collect()
}

fn same_tree(one: &Tree, other: &Tree, items: usize) {
    for at in 0..items {
        assert_eq!(one.parent(at), other.parent(at), "the call that item {at} is a step of");
        assert_eq!(one.steps(at), other.steps(at), "the steps of item {at}");
        assert_eq!(one.is_over(at), other.is_over(at), "whether the turn of item {at} is over");
    }
}

fn set_slots(log: &crate::chat::ChatLog, tree: &Tree, from: usize, prev: &[Slot]) -> Vec<Slot> {
    slots_hiding(HideCalls::Nothing, Thoughts::On, Calls::Grouped, log.history, &log.items, &[], tree, from, prev, None)
}

#[test]
fn a_tree_that_is_set_again_from_a_turn_is_the_tree_of_all_the_rows_whether_the_tree_it_was_given_is_taken_or_copied() {
    let (log, _) = told_log(48);
    let items = &log.items;
    let whole = Tree::of(items);
    let starts = turn_starts(items);
    assert!(starts.len() >= 40, "{}", starts.len());
    for &start in starts.iter().skip(1).step_by(7) {
        let before = Tree::of(&items[..start]);
        same_tree(&Tree::of_from_taking(items, start, before.clone()), &whole, items.len());
        same_tree(&Tree::of_from(items, start, &before), &whole, items.len());
    }
}

#[test]
fn what_it_costs_to_set_the_tree_from_the_last_turn_is_the_same_in_a_thread_of_four_times_the_turns() {
    let cost = |turns: usize| {
        let log = plain_log(turns);
        let start = *turn_starts(&log.items).last().expect("a turn");
        let before = Tree::of(&log.items);
        let (tree, asked) = asked_in(|| Tree::of_from_taking(&log.items, start, before));
        assert_eq!(tree.parent(start + 1), None);
        asked
    };
    let (short, long) = (cost(200), cost(800));
    assert!(long.bytes <= short.bytes + 1024 && long.requests <= short.requests + 8, "a Thread of 800 turns asks for more than one of 200: {short:?} against {long:?}");
    assert!(long.bytes < 16 << 10, "{long:?}");
}

#[test]
fn slots_that_are_set_again_from_a_turn_are_the_slots_of_all_the_rows_and_the_ones_before_it_stand_where_they_were() {
    let (log, _) = told_log(48);
    let items = &log.items;
    let tree = Tree::of(items);
    let whole = set_slots(&log, &tree, 0, &[]);
    for &start in turn_starts(items).iter().skip(1).step_by(5) {
        // What was set before the turn came, and what was set when a few of its rows had.
        for told in [start, (start + 3).min(items.len())] {
            let earlier = Tree::of(&items[..told]);
            let prev = slots_hiding(HideCalls::Nothing, Thoughts::On, Calls::Grouped, log.history, &items[..told], &[], &earlier, 0, &[], None);
            let mut slots = prev.clone();
            let was = slots_hiding_in(HideCalls::Nothing, Thoughts::On, Calls::Grouped, log.history, items, &[], &tree, start, &mut slots, None);
            assert_eq!(slots, whole, "set again from {start} over the slots of {told} rows");
            assert_eq!(set_slots(&log, &tree, start, &prev), whole, "the copying way says the same");
            assert_eq!(was.slots, prev[was.at..], "what stood from the place it began at is given back");
            assert!(was.at == start || was.at == 0, "{} for a turn at {start}", was.at);
        }
    }
}

#[test]
fn what_it_costs_to_set_the_slots_from_the_last_turn_is_the_same_in_a_thread_of_four_times_the_turns() {
    let cost = |turns: usize| {
        let log = plain_log(turns);
        let items = &log.items;
        let start = *turn_starts(items).last().expect("a turn");
        let tree = Tree::of(items);
        let mut slots = set_slots(&log, &tree, 0, &[]);
        let (was, asked) = asked_in(|| slots_hiding_in(HideCalls::Nothing, Thoughts::On, Calls::Grouped, 0, items, &[], &tree, start, &mut slots, None));
        assert_eq!(was.at, start, "the slots before the last turn stood where they were");
        assert_eq!(slots.len(), items.len());
        asked
    };
    let (short, long) = (cost(200), cost(800));
    assert!(long.bytes <= short.bytes + 1024 && long.requests <= short.requests + 8, "a Thread of 800 turns asks for more than one of 200: {short:?} against {long:?}");
    assert!(long.bytes < 32 << 10, "{long:?}");
}

/// What a word that streams into the last answer costs, in the window, in a Thread of `turns` turns that was loaded as a session is loaded.
fn a_streamed_word(cx: &mut TestAppContext, turns: usize) -> Cost {
    let scene = Scene { name: "law", history: Vec::new(), later: Vec::new(), front: true, find: false };
    let opened = with_test_calls(Calls::Grouped, || scene.open(cx, BIG));
    let watch = Watch::new(cx, &opened);
    let (handle, terminal, view) = (opened.handle, opened.terminal.clone(), opened.view.clone());
    let batches = history_batches(turns);
    let events: usize = batches.iter().map(Vec::len).sum();
    hear(cx, handle, &terminal, &view, before_the_history(events));
    for batch in batches {
        hear(cx, handle, &terminal, &view, batch);
    }
    hear(cx, handle, &terminal, &view, after_the_history(events));
    opened.settle(cx, 600);
    hear(cx, handle, &terminal, &view, vec![user("Now go through the rest of the rows"), Event::Started, said("First words of an answer ".into(), true)]);
    opened.settle(cx, 300);
    measure(cx, &opened, &watch, |cx| {
        for k in 0..STREAM {
            opened.pass(cx, FRAME);
            hear(cx, handle, &terminal, &view, vec![said(format!("token{k} "), false)]);
        }
    })
}

#[gpui_kit::test]
fn a_word_that_streams_into_the_last_answer_costs_the_tree_and_the_slots_the_same_in_a_thread_of_four_times_the_turns(cx: &mut TestAppContext) {
    let (short, long) = (a_streamed_word(cx, 100), a_streamed_word(cx, 400));
    for part in [Phase::Tree, Phase::Slots] {
        let (one, other) = (short.phases[part as usize], long.phases[part as usize]);
        assert!(
            other.bytes <= one.bytes + (STREAM as u64) * 8 * 1024 && other.requests <= one.requests + (STREAM as u64) * 8,
            "{}: a word asks for more in a Thread of 400 turns than in one of 100: {one:?} against {other:?}",
            part.name()
        );
    }
}

/// What the window's own draw asked of the allocator in each frame of a turn of `calls` calls that is at work with nothing told: the line under the rows, the pill over the field and the
/// chips read what the turn is doing again in every frame, and none of it has changed.
fn a_frame_at_rest_in_a_turn(cx: &mut TestAppContext, calls: usize) -> crate::testkit::alloc::Asked {
    let (lines, _) = run_long_turn(cx, calls);
    let line = lines.iter().find(|line| line.op == "long_turn_frame_at_rest").expect("a frame at rest was measured");
    let per = line.per as u64;
    let drawn = line.cost.phases[Phase::Frame as usize];
    crate::testkit::alloc::Asked { bytes: drawn.bytes / per, requests: drawn.requests / per }
}

#[gpui_kit::test]
fn a_frame_in_which_nothing_was_told_asks_the_same_in_a_turn_of_four_times_the_calls(cx: &mut TestAppContext) {
    let (short, long) = (a_frame_at_rest_in_a_turn(cx, 100), a_frame_at_rest_in_a_turn(cx, 400));
    assert!(
        long.requests <= short.requests + short.requests / 5 && long.bytes <= short.bytes + short.bytes / 5,
        "a frame asks for more in a turn of 400 calls than in one of 100: {short:?} against {long:?}"
    );
}

fn ended(id: &str, title: &str) -> Event {
    Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details: Vec::new(), stopped: false }
}

#[test]
fn what_the_line_says_of_a_turn_that_the_rows_keep_is_what_a_new_read_of_it_says_after_each_thing_it_is_told() {
    use crate::activity::{Now, Verb};
    use crate::chat_ui::live_line::{doing_in, facts, pill_counts_helpers};
    let mut told = vec![Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }, user("Go through the steps"), Event::Started];
    told.extend((0..30).flat_map(call_events));
    // Two calls that go on together, then each of them ends, and the agent says that it is done with them.
    told.extend([
        began("g1", "Run cargo build", "execute"),
        began("g2", "Read src/last.rs", "read"),
        ended("g2", "Read src/last.rs"),
        ended("g1", "Run cargo build"),
        said("It builds.".into(), true),
    ]);
    let mut log = crate::chat::ChatLog::default();
    let mut with_words = 0;
    for event in told {
        log.apply(event);
        // The same rows in a list that no log holds are read each time, and are what the rows that the log keeps must say.
        let fresh: Vec<Item> = log.items.to_vec();
        let words = doing_in(&log.items, Some(&log));
        assert_eq!(words, doing_in(&fresh, Some(&log)), "after {} rows", fresh.len());
        assert_eq!(doing_in(&log.items, Some(&log)), words, "asked again after {} rows", fresh.len());
        with_words += usize::from(words.is_some());
        if let Some(line) = facts(&log, false, None) {
            assert_eq!(line.kinds, crate::activity::turn_kinds(&fresh), "the kinds of the tools after {} rows", fresh.len());
        }
        let several = matches!(crate::activity::of_items(&fresh, true).now, Some(Now::At { ref act, same }) if same > 1 && act.verb == Verb::Agent);
        assert_eq!(pill_counts_helpers(&log), several, "after {} rows", fresh.len());
    }
    assert!(with_words >= 30, "the line had words for few of the steps: {with_words}");
}

/// What a word that streams into the last answer costs once the person has been up to the first message, and the rows of every turn are built (the list was widened to the top).
fn a_streamed_word_with_every_row_built(cx: &mut TestAppContext, turns: usize) -> Cost {
    let scene = Scene { name: "law", history: Vec::new(), later: Vec::new(), front: true, find: false };
    let opened = with_test_calls(Calls::Grouped, || scene.open(cx, BIG));
    let watch = Watch::new(cx, &opened);
    let (handle, terminal, view) = (opened.handle, opened.terminal.clone(), opened.view.clone());
    let batches = history_batches(turns);
    let events: usize = batches.iter().map(Vec::len).sum();
    hear(cx, handle, &terminal, &view, before_the_history(events));
    for batch in batches {
        hear(cx, handle, &terminal, &view, batch);
    }
    hear(cx, handle, &terminal, &view, after_the_history(events));
    opened.settle(cx, 600);
    cx.update(|cx| view.update(cx, |view, cx| view.glide_to(0, cx)));
    opened.settle(cx, 1500);
    opened.to_the_end(cx);
    let built = cx.update(|cx| view.read(cx).rows.len());
    assert!(built > turns * 8, "the rows of the turns were built: {built} rows for {turns} turns");
    hear(cx, handle, &terminal, &view, vec![user("And the rows after those"), Event::Started, said("First words of another answer ".into(), true)]);
    opened.settle(cx, 300);
    measure(cx, &opened, &watch, |cx| {
        for k in 0..STREAM {
            opened.pass(cx, FRAME);
            hear(cx, handle, &terminal, &view, vec![said(format!("token{k} "), false)]);
        }
    })
}

#[gpui_kit::test]
fn a_word_that_streams_into_the_last_answer_copies_none_of_the_rows_that_were_built_for_the_turns_before_it(cx: &mut TestAppContext) {
    let (short, long) = (a_streamed_word_with_every_row_built(cx, 100), a_streamed_word_with_every_row_built(cx, 400));
    for part in [Phase::Sync, Phase::Signs, Phase::Rows] {
        let (one, other) = (short.phases[part as usize], long.phases[part as usize]);
        assert!(
            other.bytes <= one.bytes + (STREAM as u64) * 4 * 1024 && other.requests <= one.requests + (STREAM as u64) * 4,
            "{}: a word asks for more bytes in a Thread of 400 turns than in one of 100: {one:?} against {other:?}",
            part.name()
        );
    }
}

/// What one more call of a turn that is at work and has `calls` calls asks of the allocator in each part of the window's work, for one call: a frame is drawn before each, and the events of the
/// call are told.
fn one_more_call(cx: &mut TestAppContext, calls: usize) -> Line {
    let (lines, _) = run_long_turn(cx, calls);
    lines.into_iter().find(|line| line.op == "long_turn_one_more_call").expect("a call was added to the turn")
}

#[gpui_kit::test]
fn one_more_call_asks_the_allocator_for_the_same_in_a_turn_of_sixteen_times_the_calls(cx: &mut TestAppContext) {
    let (short, long) = (one_more_call(cx, 100), one_more_call(cx, 1_600));
    let per = |line: &Line, part: Phase| line.cost.phases[part as usize].requests / line.per as u64;
    // The draw of the frame that follows a change read the whole turn to say what it was doing, and a turn of sixteen times the calls was read sixteen times as long.
    let (one, other) = (per(&short, Phase::Frame), per(&long, Phase::Frame));
    assert!(other <= one + one / 4 + 64, "a frame after a call asks for more in a turn of 1,600 calls than in one of 100: {one} against {other} requests");
    let (one, other) = (short.cost.asked.requests / short.per as u64, long.cost.asked.requests / long.per as u64);
    assert!(other <= one + one / 4, "one more call asks for more in a turn of 1,600 calls than in one of 100: {one} against {other} requests");
}
