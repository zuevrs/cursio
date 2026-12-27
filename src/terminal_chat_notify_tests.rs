//! What a pane's terminal tells its window when its program says the conversation (`hear_chat`, `b496`, `fix159` t4). `hear_chat` changes the conversation
//! (`self.chat`) and leaves the telling to the batch that held the event: `handle_events` ends with one `cx.notify()`, and that is the only way a window is told in the
//! app. A caller that comes to `hear_chat` another way (the tests of the chat window do, through `hears`) tells nobody, and what that is worth is NOT decided here:
//! a `hear_chat` that notifies by itself was tried and turned four tests of the workspace red (a hidden tab's Thread that loses its place, a picker of turns, the
//! count of what asks for a frame while an agent works), so it is held and told in the report of `fix159`, with the patch. What is pinned here is what an idle Thread
//! asks of its window, which holds with the notify and without it: a heartbeat (`Event::Beat`, which an idle Thread hears and `Hearing` skips) and a line that is no
//! event change nothing and tell nobody, a batch of the pane's pump that holds nothing else is no telling either (`handle_events`: it was one for each batch, and a Thread at rest hears a heartbeat a
//! second), any other batch is one telling, and what comes together in one batch is one drawing.
//! The clock is the window's motion clock and the executor's, which a test moves by hand.

use super::*;
use crate::chat::Event;
use crate::theme::{Appearance, Theme};
use crate::testkit::wire::pane_info_for_test;
use gpui_kit::{AppContext as _, Entity, TestAppContext};
use std::cell::Cell;
use std::rc::Rc;

/// A terminal that is attached to nothing, and how many times it has told its window that it changed (`cx.notify()`: the window draws it again for each).
fn pane(id: u32, cx: &mut TestAppContext) -> (Session, Entity<Terminal>, Rc<Cell<u32>>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &pane_info_for_test(id), palette, cx)));
    session.unregister(id);
    let told = Rc::new(Cell::new(0));
    cx.update(|cx| {
        let told = told.clone();
        cx.observe(&terminal, move |_, _| told.set(told.get() + 1)).detach();
    });
    (session, terminal, told)
}

/// The program says this one event, by the way the tests of the chat window have: `hear_chat` called as it is when a batch holds it.
fn hear(cx: &mut TestAppContext, terminal: &Entity<Terminal>, event: Event) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(std::slice::from_ref(&event), cx)));
    cx.run_until_parked();
}

/// The same event, as it comes in a batch of the pane's own pump (`handle_events`), which tells the window once at its end.
fn arrive(cx: &mut TestAppContext, terminal: &Entity<Terminal>, events: &[Event]) {
    let batch = events.iter().map(|event| Incoming::Chat(serde_json::to_string(event).expect("an event is JSON"))).collect();
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.handle_events(batch, cx)));
    cx.run_until_parked();
}

/// Time passes for the window and for what waits in the executor.
fn pass(cx: &mut TestAppContext, time: Duration) {
    crate::widgets::advance_clock(time);
    cx.executor().advance_clock(time);
    cx.run_until_parked();
}

fn begin(cx: &mut TestAppContext, terminal: &Entity<Terminal>) {
    hear(cx, terminal, Event::Reset);
    hear(cx, terminal, Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) });
}

#[gpui_kit::test]
fn a_heartbeat_and_what_is_not_json_change_nothing_and_tell_nobody(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_session, terminal, told) = pane(82, cx);
    begin(cx, &terminal);
    let before = told.get();
    for _ in 0..10 {
        hear(cx, &terminal, Event::Beat);
    }
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hear_chat("this is not an event", cx)));
    cx.run_until_parked();
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hear_chat("{\"kind\":\"an event that a newer program says\"}", cx)));
    cx.run_until_parked();
    assert_eq!(told.get(), before, "ten heartbeats and two lines that are no event of ours: the conversation is what it was, and the window is not asked to draw it");
}

#[gpui_kit::test]
fn a_heartbeat_is_still_the_program_printing_for_the_clock_of_its_output(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_session, terminal, _told) = pane(85, cx);
    begin(cx, &terminal);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.age(Duration::from_secs(3600))));
    let silent = cx.update(|cx| terminal.read(cx).silent_for());
    assert!(silent >= Duration::from_secs(3600), "a pane that printed nothing for an hour is silent for an hour: {silent:?}");
    // The heartbeat no longer wakes the pane when it comes alone (`Sink::feed`), and the wake was what told this clock that the program printed: a Thread at work whose program beats
    // is not one that went quiet (`forget_stale`).
    hear(cx, &terminal, Event::Beat);
    let silent = cx.update(|cx| terminal.read(cx).silent_for());
    assert!(silent < Duration::from_secs(5), "a heartbeat is the program printing: {silent:?}");
}

#[gpui_kit::test]
fn an_agent_that_could_not_be_opened_tells_its_window_once_for_the_whole_of_its_card(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_session, terminal, told) = pane(84, cx);
    let before = told.get();
    let events = crate::chat_states::not_brought_back_events("Claude", "/w", &crate::chat_states::NotBroughtBack::NotInstalled("claude".into()));
    assert!(events.len() > 1, "the card is several events: {events:?}");
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.fail_to_open(&events, Some("claude"), cx)));
    cx.run_until_parked();
    assert_eq!(told.get() - before, 1, "the card is drawn when it is made (`hear_chat` tells nobody), and its events are one drawing");
    assert!(cx.update(|cx| terminal.read(cx).chat().is_some()), "and the Thread stands");
}

#[gpui_kit::test]
fn an_idle_thread_that_hears_nothing_but_heartbeats_tells_its_window_nothing_and_a_batch_with_news_is_one_telling(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_session, terminal, told) = pane(83, cx);
    begin(cx, &terminal);
    // MENDED to the new fact (rule 8; the line said: `assert_eq!(told.get() - before, 10, "one telling for each batch, as before")`): a batch of the pane's pump that holds nothing but heartbeats and lines
    // that are no event of ours is no news, and is not told to the window. A Thread at rest hears nothing else, once a second for each Thread that there is: every one of those tellings drew
    // the pane again and made the state of its Thread again (`ChatView::sync`, `States::state`), which was most of what a big window cost while nobody did anything. A minute of heartbeats, in
    // batches of one and of two, and a line that is no event among them: not one telling (it was one for each batch, sixty and more).
    let before = told.get();
    for beat in 0..60 {
        pass(cx, Duration::from_millis(1000));
        let batch = if beat % 3 == 0 {
            vec![Incoming::Chat(serde_json::to_string(&Event::Beat).expect("an event is JSON")), Incoming::Chat("this is not an event".to_string())]
        } else {
            vec![Incoming::Chat(serde_json::to_string(&Event::Beat).expect("an event is JSON"))]
        };
        cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.handle_events(batch, cx)));
        cx.run_until_parked();
    }
    assert_eq!(told.get() - before, 0, "a minute of heartbeats tells the window nothing");
    // Nothing arrives: nothing is told, however long the clock goes.
    let quiet = told.get();
    for _ in 0..10 {
        pass(cx, Duration::from_millis(100));
    }
    assert_eq!(told.get(), quiet, "an idle Thread that hears nothing asks for no frame at all");
    // Three events in one batch are one telling: the window draws once for what came together.
    arrive(cx, &terminal, &[Event::User { text: "hi".into(), queued: false, files: Vec::new() }, Event::Said { text: "ok".into(), fresh: true }, Event::Beat]);
    assert_eq!(told.get() - quiet, 1, "three events that came together are one drawing");
}

#[gpui_kit::test]
fn an_interrupted_return_survives_the_shell_and_rejects_an_earlier_hook(cx: &mut TestAppContext) {
    let (_session, terminal, _) = pane(87, cx);
    let id = "topic_27";
    cx.update(|cx| terminal.update(cx, |term, _| {
        term.resumes("previous".into());
        term.agent_says_session("screen");
    }));
    arrive(cx, &terminal, &[
        Event::Hello { who: "worker".into(), cwd: "/root".into(), ready: false, session: Some(id.into()) },
        Event::Hello { who: "worker".into(), cwd: "/root".into(), ready: true, session: Some(id.into()) },
        Event::Resumed { loaded: true, told: 0 },
        Event::User { text: "question".into(), queued: false, files: vec![] },
        Event::Started,
        Event::Said { text: "fragment".into(), fresh: true },
    ]);
    cx.update(|cx| terminal.update(cx, |term, cx| {
        assert_eq!(term.session(), Some(id));
        assert_eq!(term.resumed_from(), None);
        assert!(term.chat_hearing.reconnected());
        term.hears(&[Event::Over], cx);
        term.process_is("cursio", cx);
        term.process_is("zsh", cx);
        assert!(term.chat().unwrap().over);
        assert_eq!(term.session(), Some(id));
        assert!(term.confirmed_return(id));
        assert!(term.interrupted_return());
        assert!(!term.confirmed_return("screen"));
        assert!(!term.confirmed_return("previous"));
    }));
}

#[gpui_kit::test]
fn a_replacement_does_not_inherit_the_launch_or_a_hook(cx: &mut TestAppContext) {
    let (_session, terminal, _) = pane(89, cx);
    begin(cx, &terminal);
    cx.update(|cx| terminal.update(cx, |term, cx| {
        term.resumes("s1".into());
        term.hears(&[Event::Resumed { loaded: false, told: 0 }], cx);
        assert!(term.confirmed_return("s1"));
        term.hears(&[Event::Reset], cx);
        term.agent_says_session("s1");
        assert_eq!(term.session(), None);
        assert_eq!(term.thread_goes_back_to(), None);
        term.hears(&[Event::Hello { who: "other".into(), cwd: "/new".into(), ready: true, session: Some("s2".into()) }], cx);
        assert_eq!(term.session(), Some("s2"));
        assert!(!term.confirmed_return("s2"));
        assert_eq!(term.resumed_from(), None);
        term.hears(&[Event::Hello { who: "other".into(), cwd: "/new".into(), ready: true, session: None }], cx);
        assert_eq!(term.session(), None);
    }));
}

#[gpui_kit::test]
fn a_restored_thread_stays_available_after_wake_and_replay(cx: &mut TestAppContext) {
    let (_session, terminal, _) = pane(93, cx);
    let id = "thread_82";
    let hello = |ready| Event::Hello { who: "worker".into(), cwd: "/project".into(), ready, session: Some(id.into()) };
    cx.update(|cx| terminal.update(cx, |term, _| term.resumes(id.into())));
    let check = |cx: &mut TestAppContext, live: bool, confirmed: bool| {
        cx.update(|cx| {
            let term = terminal.read(cx);
            let log = term.chat().unwrap();
            assert_eq!(log.ready && !log.asleep && !log.waking && !log.over, live);
            assert_eq!(term.resumed_from(), Some(id));
            assert_eq!(term.confirmed_return(id), confirmed);
        });
    };
    arrive(cx, &terminal, &[hello(false), hello(true), Event::Resumed { loaded: false, told: 0 }]);
    check(cx, true, true);
    for _ in 0..2 {
        arrive(cx, &terminal, &[Event::Asleep { on: true }, Event::Asleep { on: false }, hello(false)]);
        check(cx, false, false);
        arrive(cx, &terminal, &[hello(true)]);
        check(cx, true, true);
        cx.update(|cx| terminal.update(cx, |term, _| assert!(term.chat_hearing.reconnected())));
        arrive(cx, &terminal, &[hello(true), Event::Reset, hello(true), Event::Asleep { on: false },
            Event::Resumed { loaded: false, told: 0 }]);
        check(cx, true, true);
    }
    // The replay ring can lose its oldest rows, including Resumed. A
    // completed sleep flag alone cannot identify which load it belonged to.
    arrive(cx, &terminal, &[Event::Reset, hello(true), Event::Asleep { on: false }]);
    check(cx, true, false);
    arrive(cx, &terminal, &[Event::Reset, hello(false), Event::Asleep { on: false }]);
    check(cx, false, false);
    arrive(cx, &terminal, &[hello(true)]);
    check(cx, true, true);
}
