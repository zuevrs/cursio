//! A helper that is at work when its turn is over keeps the Thread's beat of a second (`time_keeping.rs`), so that its row can say `Quiet for 10m` in the second it is due, and the first beat after
//! the helper has ended finds nothing to count. The beat is moved by hand, a second at a time, as the executor of the window's test keeps its clock.

use super::*;
use crate::chat::{Detail, How};

/// A turn of an agent whose helper answers in a turn of its own: the call that handed the work over goes on when the turn ends.
fn a_turn_that_hands_work_over() -> Vec<Event> {
    vec![
        Event::Hello { who: "Hermes Agent".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) },
        Event::User { text: "split the work".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::ToolBegan { id: "h1".into(), title: "Look at the loaders".into(), kind: "subagent".into(), parent: None, agent: None, args: None },
        Event::ToolBegan { id: "r1".into(), title: "Read src/a.rs".into(), kind: "read".into(), parent: Some("h1".into()), agent: None, args: None },
    ]
}

fn the_turn_ends() -> Vec<Event> {
    vec![Event::Done { how: How::Fine, words: "done".into(), secs: 1 }]
}

/// The end of the helper's call, as the agent tells it.
fn the_helper_ends() -> Vec<Event> {
    vec![Event::ToolEnded { id: "h1".into(), title: "Look at the loaders".into(), ok: true, details: vec![Detail::Output("done".to_string())], stopped: false }]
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

/// Whether the turn is over and the helper's call stands at work after it.
fn helper_outlives_turn(cx: &TestAppContext, view: &Entity<ChatView>) -> bool {
    cx.read(|cx| view.read(cx).terminal.read(cx).chat().is_some_and(|log| log.working.is_none() && log.going_on == ["h1".to_string()]))
}

#[gpui_kit::test]
fn a_helper_at_work_after_its_turn_keeps_the_beat_until_it_ends(cx: &mut TestAppContext) {
    let (_guard, _handle, terminal, view) = chat_window(cx, true, a_turn_that_hands_work_over());
    assert!(keeps(cx, &view), "a turn is at work: it is counted in seconds");
    hear(cx, &terminal, &the_turn_ends());
    assert!(helper_outlives_turn(cx, &view), "the turn is over and the call that handed the work over is at work still");
    beats(cx, 1);
    assert!(keeps(cx, &view), "the helper is at work and its notice is a look at the clock: the first beat after the turn does not end the beat");
    let redraws = std::rc::Rc::new(std::cell::Cell::new(0u32));
    let _watch = cx.update(|cx| {
        let redraws = redraws.clone();
        cx.observe(&view, move |_, _| redraws.set(redraws.get() + 1))
    });
    beats(cx, 6);
    assert!(keeps(cx, &view), "it goes on for as long as the helper works");
    assert!(redraws.get() >= 1, "and the Thread is drawn again now and then, so that the notice shows in the second it is due");
    hear(cx, &terminal, &the_helper_ends());
    beats(cx, 1);
    assert!(!keeps(cx, &view), "the helper ended and nothing else is counted: the first beat after it ends the beat");
}

#[gpui_kit::test]
fn a_thread_whose_helper_ended_with_its_turn_keeps_no_beat(cx: &mut TestAppContext) {
    let (_guard, _handle, terminal, view) = chat_window(cx, true, a_turn_that_hands_work_over());
    hear(cx, &terminal, &the_helper_ends());
    hear(cx, &terminal, &the_turn_ends());
    beats(cx, 1);
    assert!(!keeps(cx, &view), "every helper of it is over: a Thread at rest costs nothing");
}
