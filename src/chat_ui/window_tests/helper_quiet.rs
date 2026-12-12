//! A helper at work that has said nothing for ten minutes is quiet: its card in the Thread and its row in the list of the Thread's helpers say so, and a word of the helper (a call that
//! begins under its card) ends that. The helpers' last words are moved back by hand, so that no test waits for ten minutes.

use super::live_waits::{drawn, hear};
use super::*;
use crate::chat::{Detail, Item};
use crate::chat_ui::subagent_card::{Phase, QUIET_AFTER, Read, read_card};
use std::time::Duration;

fn told(extra: Vec<Event>) -> Vec<Event> {
    // The turn is at work: a window keeps the clocks of the calls only while it is (`ChatView::sync`), and a helper that was never seen at work has no silence to count.
    let mut told = vec![Event::User { text: "split the work".into(), queued: false, files: Vec::new() }, Event::Started];
    told.extend(extra);
    told
}

/// A call that begins a helper, as the agent tells it.
fn begins(id: &str, title: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: title.into(), kind: "subagent".into(), parent: None, agent: None, args: None }
}

/// A call of the helper's own: a read that is at work.
fn reads(id: &str, title: &str, parent: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: title.into(), kind: "read".into(), parent: Some(parent.into()), agent: None, args: None }
}

fn ends(id: &str, title: &str) -> Event {
    Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details: vec![Detail::Output("done".to_string())], stopped: false }
}

/// The helpers' last words are moved back by `by`, as if the window had seen them that much earlier.
fn age(cx: &mut TestAppContext, view: &Entity<ChatView>, by: Duration) {
    view.update(cx, |view, _| {
        for spoke in view.helper_spoke.values_mut() {
            spoke.at = spoke.at.checked_sub(by).expect("a clock that has run for that long");
        }
    });
}

/// How the card at `ix` reads now.
fn read_of(cx: &mut TestAppContext, view: &Entity<ChatView>, ix: usize) -> Read {
    cx.update(|cx| {
        let this = view.read(cx);
        let log = this.terminal.read(cx).chat().expect("a conversation");
        let Item::Tool(tool) = &log.items[ix] else { panic!("a call at {ix}") };
        read_card(this, tool, ix, this.tree.state(&log.items, ix), cx).expect("a card")
    })
}

#[gpui_kit::test]
fn a_helper_at_work_that_said_nothing_for_ten_minutes_is_quiet_and_a_word_of_it_ends_that(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, told(vec![begins("h1", "Look at the loaders"), reads("r1", "Read src/a.rs", "h1")]));
    drawn(cx, handle, &view, 860.0, 900.0);
    let read = read_of(cx, &view, 1);
    assert!(read.phase == Phase::Working && !read.quiet, "a helper that has just begun is at work and not quiet");
    let at_work = read.status.words.clone();
    age(cx, &view, QUIET_AFTER - Duration::from_secs(60));
    drawn(cx, handle, &view, 860.0, 900.0);
    assert!(!read_of(cx, &view, 1).quiet, "nine minutes are not ten");
    age(cx, &view, Duration::from_secs(120));
    drawn(cx, handle, &view, 860.0, 900.0);
    let read = read_of(cx, &view, 1);
    assert!(read.quiet && read.phase == Phase::Working, "eleven minutes without a word: quiet, and still at work");
    assert!(read.status.words != at_work && !read.status.moving, "the line says that, and does not shimmer as one at work does: {:?}", read.status);
    // A step of the helper's own is a word of it.
    hear(cx, handle, &terminal, &view, vec![reads("r2", "Read src/b.rs", "h1")]);
    drawn(cx, handle, &view, 860.0, 900.0);
    assert!(!read_of(cx, &view, 1).quiet, "the helper spoke: it is not quiet any more");
}

#[gpui_kit::test]
fn a_helper_that_ended_is_not_called_quiet_however_long_ago_it_spoke(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, told(vec![begins("h1", "Look at the loaders")]));
    drawn(cx, handle, &view, 860.0, 900.0);
    age(cx, &view, QUIET_AFTER * 2);
    drawn(cx, handle, &view, 860.0, 900.0);
    assert!(read_of(cx, &view, 1).quiet, "it has been quiet for twenty minutes");
    hear(cx, handle, &terminal, &view, vec![ends("h1", "Look at the loaders")]);
    drawn(cx, handle, &view, 860.0, 900.0);
    let read = read_of(cx, &view, 1);
    assert!(read.phase == Phase::Done && !read.quiet, "it ended: that is what its row says now");
}

#[gpui_kit::test]
fn the_list_of_the_threads_helpers_says_it_of_the_same_helper_and_keeps_the_line_in_a_dense_list(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let helpers = (1..=5).flat_map(|n| [begins(&format!("h{n}"), &format!("Helper {n}")), reads(&format!("r{n}"), "Read src/a.rs", &format!("h{n}"))]).collect();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, told(helpers));
    drawn(cx, handle, &view, 860.0, 900.0);
    let listing = cx.update(|cx| view.read(cx).sub_listing(cx));
    assert_eq!(listing.active.len(), 5);
    assert!(listing.active.iter().all(|entry| !entry.quiet), "none has been at work for long");
    age(cx, &view, QUIET_AFTER + Duration::from_secs(30));
    drawn(cx, handle, &view, 860.0, 900.0);
    let listing = cx.update(|cx| view.read(cx).sub_listing(cx));
    assert!(listing.active.iter().all(|entry| entry.quiet && entry.working() && !entry.says.is_empty()), "every one of them is quiet, and its row has a line that says it: {:?}", listing.active);
}
