//! A Thread in a tab behind the one in front keeps no beat of a second (`in_front.rs`): nobody sees its seconds. What it counts is read from its log when its tab comes to the front,
//! and the beat begins again then. The window tells each Thread where it stands (`Workspace::tune_history`); here the Thread is told by hand, and the clock of the executor is moved a
//! second at a time, as for the beat of a Thread in front (`time_keeping.rs`). The Thread here is the view of a window and is drawn by its own motion (a turn at work moves a mark), so
//! what is read is whether the beat runs; what the beat asks of the window for a Thread that is not drawn is counted in `workspace/hidden_threads_tests.rs`.

use super::*;
use crate::chat::How;

/// A turn that began and has not ended.
fn at_work() -> Vec<Event> {
    vec![Event::User { text: "go".into(), queued: false, files: Vec::new() }, Event::Started]
}

/// A turn that ended and left nothing running.
fn a_quiet_turn() -> Vec<Event> {
    vec![Event::User { text: "hello".into(), queued: false, files: Vec::new() }, Event::Said { text: "Hello.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }]
}

/// Tells the Thread what its program says, as the pane does.
fn hear(cx: &mut TestAppContext, terminal: &Entity<Terminal>, events: &[Event]) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(events, cx);
            cx.notify();
        })
    });
}

/// `seconds` seconds on the clock of the executor, one at a time, so that each beat is run in its turn.
fn beats(cx: &mut TestAppContext, seconds: u32) {
    for _ in 0..seconds {
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
    }
}

fn keeps(cx: &TestAppContext, view: &Entity<ChatView>) -> bool {
    cx.read(|cx| view.read(cx).keeps_time())
}

/// The window's word to the Thread: in a tab behind the one in front, or in front.
fn told(cx: &mut TestAppContext, view: &Entity<ChatView>, in_front: bool) {
    cx.update(|cx| view.update(cx, |view, cx| view.set_in_front(in_front, cx)));
}

/// How many times the view is drawn again from now on.
fn counting_redraws(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (std::rc::Rc<std::cell::Cell<u32>>, Subscription) {
    let redraws = std::rc::Rc::new(std::cell::Cell::new(0u32));
    let watch = cx.update(|cx| {
        let redraws = redraws.clone();
        cx.observe(view, move |_, _| redraws.set(redraws.get() + 1))
    });
    (redraws, watch)
}

#[gpui_kit::test]
fn a_turn_that_begins_in_a_thread_behind_starts_no_beat(cx: &mut TestAppContext) {
    let (_guard, _handle, terminal, view) = chat_window(cx, true, a_quiet_turn());
    told(cx, &view, false);
    hear(cx, &terminal, &at_work());
    assert!(!keeps(cx, &view), "nobody sees the seconds of a Thread behind the tab in front: what it hears starts no beat");
    beats(cx, 10);
    assert!(!keeps(cx, &view), "and none begins as the seconds go by");
}

#[gpui_kit::test]
fn a_beat_that_runs_when_its_thread_goes_behind_ends_at_its_next_second(cx: &mut TestAppContext) {
    let (_guard, _handle, _terminal, view) = chat_window(cx, true, at_work());
    assert!(keeps(cx, &view), "the Thread in front counts the seconds of its turn");
    beats(cx, 2);
    told(cx, &view, false);
    assert!(keeps(cx, &view), "the beat that was running goes on to its next second");
    beats(cx, 1);
    assert!(!keeps(cx, &view), "the Thread went behind: the beat ends there");
    beats(cx, 5);
    assert!(!keeps(cx, &view));
}

#[gpui_kit::test]
fn a_thread_that_comes_to_the_front_counts_its_turn_again_at_once(cx: &mut TestAppContext) {
    let (_guard, _handle, _terminal, view) = chat_window(cx, true, at_work());
    told(cx, &view, false);
    beats(cx, 3);
    assert!(!keeps(cx, &view), "behind: no beat");
    let (redraws, _watch) = counting_redraws(cx, &view);
    told(cx, &view, true);
    assert!(keeps(cx, &view), "in front again with the turn still at work: the beat begins at once");
    assert!(redraws.get() >= 1, "and the Thread is drawn from its log, so that the seconds it shows are of this moment");
    let drawn = redraws.get();
    beats(cx, 2);
    assert!(redraws.get() >= drawn + 2, "each second of the turn draws it again, as before: {} after {}", redraws.get(), drawn);
}

#[gpui_kit::test]
fn a_turn_that_ended_behind_leaves_no_beat_when_the_thread_comes_to_the_front(cx: &mut TestAppContext) {
    let (_guard, _handle, terminal, view) = chat_window(cx, true, at_work());
    told(cx, &view, false);
    beats(cx, 2);
    hear(cx, &terminal, &[Event::Done { how: How::Fine, words: "done".into(), secs: 2 }]);
    told(cx, &view, true);
    assert!(!keeps(cx, &view), "the turn is over: there is nothing to count, and the Thread that comes to the front starts no beat for it");
    beats(cx, 5);
    assert!(!keeps(cx, &view));
}

#[gpui_kit::test]
fn a_thread_that_is_in_front_is_counted_as_it_was_and_the_same_word_again_changes_nothing(cx: &mut TestAppContext) {
    let (_guard, _handle, _terminal, view) = chat_window(cx, true, at_work());
    assert!(cx.read(|cx| view.read(cx).is_in_front()), "a view that was never told is in front");
    let (redraws, _watch) = counting_redraws(cx, &view);
    told(cx, &view, true);
    assert_eq!(redraws.get(), 0, "told that it is in front when it is, it draws nothing");
    assert!(keeps(cx, &view));
    beats(cx, 3);
    assert!(keeps(cx, &view), "the beat of a Thread in front is the one it had");
    told(cx, &view, false);
    told(cx, &view, false);
    assert!(!cx.read(|cx| view.read(cx).is_in_front()));
}

#[gpui_kit::test]
fn a_thread_that_goes_behind_and_comes_back_within_a_second_keeps_the_beat_it_had(cx: &mut TestAppContext) {
    let (_guard, _handle, _terminal, view) = chat_window(cx, true, at_work());
    beats(cx, 1);
    told(cx, &view, false);
    told(cx, &view, true);
    assert!(keeps(cx, &view), "the turn goes on and so does its beat");
    beats(cx, 4);
    assert!(keeps(cx, &view));
}
