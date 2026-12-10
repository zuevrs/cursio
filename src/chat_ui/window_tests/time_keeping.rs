//! A Thread keeps the beat of a second only while something is counted by it (`time_keeping.rs`): the seconds that a turn has been at work and the time that each program
//! it left running has been there. A Thread that stands at rest keeps none, so a window with a Thread in each of its tabs is not woken once a second for each of them to
//! find that there is nothing to count. The beat is moved by hand, a second at a time, as the executor of the window's test keeps its clock.

use super::*;
use crate::chat::How;
use crate::running::{Left, StopState};

/// A turn that began and has not ended.
fn at_work() -> Vec<Event> {
    vec![Event::User { text: "go".into(), queued: false, files: Vec::new() }, Event::Started]
}

/// A turn that ended and left nothing running.
fn a_quiet_turn() -> Vec<Event> {
    vec![Event::User { text: "hello".into(), queued: false, files: Vec::new() }, Event::Said { text: "Hello.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }]
}

/// A program that was left running.
fn a_program() -> Vec<Left> {
    vec![Left { pid: 4101, name: "sleep 601".into(), folder: None, since: 1_700_000_000, tail: Vec::new(), stop: StopState::Running }]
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
fn a_thread_at_rest_keeps_no_beat_and_its_seconds_draw_nothing(cx: &mut TestAppContext) {
    let (_guard, _handle, _terminal, view) = chat_window(cx, true, a_quiet_turn());
    assert!(!keeps(cx, &view), "a Thread with nothing to count has no beat that wakes the window each second");
    let (redraws, _watch) = counting_redraws(cx, &view);
    beats(cx, 5);
    assert_eq!(redraws.get(), 0, "and nothing is drawn by the seconds that go by");
    assert!(!keeps(cx, &view));
}

#[gpui_kit::test]
fn a_turn_that_begins_starts_the_beat_and_the_first_beat_after_it_ends_ends_the_beat(cx: &mut TestAppContext) {
    let (_guard, _handle, terminal, view) = chat_window(cx, true, a_quiet_turn());
    hear(cx, &terminal, &at_work());
    assert!(keeps(cx, &view), "a turn at work is counted in seconds: the beat is started by what the Thread hears");
    let (redraws, _watch) = counting_redraws(cx, &view);
    beats(cx, 2);
    assert!(redraws.get() >= 2, "each second of the turn draws the Thread again: {}", redraws.get());
    hear(cx, &terminal, &[Event::Done { how: How::Fine, words: "done".into(), secs: 2 }]);
    beats(cx, 1);
    assert!(!keeps(cx, &view), "the turn is over, and the first beat that finds nothing to count ends the beat");
    let drawn = redraws.get();
    beats(cx, 5);
    assert_eq!(redraws.get(), drawn, "a Thread at rest again is not drawn by the seconds");
}

#[gpui_kit::test]
fn a_program_that_is_left_running_keeps_the_beat_until_it_ends(cx: &mut TestAppContext) {
    let (_guard, _handle, terminal, view) = chat_window(cx, true, a_quiet_turn());
    assert!(!keeps(cx, &view));
    hear(cx, &terminal, &[Event::Running { items: a_program() }]);
    assert!(keeps(cx, &view), "the time that a program has been there is counted: the beat is started by the word that it runs");
    beats(cx, 4);
    assert!(keeps(cx, &view), "it goes on for as long as the program is there");
    hear(cx, &terminal, &[Event::Running { items: Vec::new() }]);
    beats(cx, 1);
    assert!(!keeps(cx, &view), "the program ended: so does the beat");
}

#[gpui_kit::test]
fn a_thread_that_is_made_with_a_turn_at_work_keeps_the_beat_from_the_start(cx: &mut TestAppContext) {
    let (_guard, _handle, _terminal, view) = chat_window(cx, true, at_work());
    assert!(keeps(cx, &view), "a view that opens on a Thread at work counts its seconds at once, with no event to start it");
}

fn starting(who: &str) -> Vec<Event> {
    vec![Event::Reset, Event::Hello { who: who.into(), cwd: "/w".into(), ready: false, session: None }]
}

#[gpui_kit::test]
fn the_start_of_an_agent_whose_card_names_a_long_one_keeps_the_beat_until_it_is_up(cx: &mut TestAppContext) {
    // The line over the rows counts the seconds of a start that takes about a minute (dsh, Hermes Agent), so the Thread is drawn again each second of it, and the first beat after the agent is up ends it.
    for who in ["dsh", "Hermes Agent"] {
        let (_guard, _handle, terminal, view) = chat_window(cx, true, a_quiet_turn());
        assert!(!keeps(cx, &view), "{who}: a Thread at rest keeps no beat");
        hear(cx, &terminal, &starting(who));
        assert!(keeps(cx, &view), "{who}: the start is counted in seconds: the beat is started by the word that the agent is on its way up");
        let (redraws, _watch) = counting_redraws(cx, &view);
        beats(cx, 3);
        assert!(redraws.get() >= 3, "{who}: each second of the start draws the Thread again: {}", redraws.get());
        assert!(keeps(cx, &view), "{who}: and it goes on for as long as the start does");
        hear(cx, &terminal, &[Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }]);
        beats(cx, 1);
        assert!(!keeps(cx, &view), "{who}: the agent is up and the first beat after it finds nothing to count");
    }
}

#[gpui_kit::test]
fn a_view_that_opens_on_a_long_start_keeps_the_beat_from_the_start_and_the_start_of_another_agent_keeps_none(cx: &mut TestAppContext) {
    for (who, counted) in [("dsh", true), ("Claude Code", false)] {
        let (_guard, _handle, _terminal, view) = chat_window(cx, true, starting(who));
        assert_eq!(keeps(cx, &view), counted, "{who}: a view that opens on a start counts its seconds at once where the card names a long one, and keeps no clock for a start that is quiet for six seconds");
    }
}
