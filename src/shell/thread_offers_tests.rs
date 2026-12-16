//! The card of the rail for a Thread that asks a question with choices (`thread_offers.rs`): the card has the choices to press, a press answers
//! THAT Thread once and no other that is called alike, a press that was held while the Thread went on to ask something else sends nothing, words
//! at a question of choices stay refused and words at a question that takes them stay the answer, and what asks leave to run has no choice made
//! of it. The shell is GPUI's test platform over a session that is closed (the link is pretended up where a send is the point); the panes are
//! stand-ins whose program tells what an agent tells, nothing is started and no real agent is asked.

use super::*;
use crate::chat::{AskKind, Detail, Event, Input, Shape};
use crate::config::{Config, State};
use crate::session::Session;
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

/// Two Threads of one program: the same name on the rail, and a pane each.
const FIRST: u32 = 93;
const SECOND: u32 = 94;

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

/// The window's shell with an answer held for `undo` seconds before it is sent (0 sends it at once).
fn opened(cx: &mut TestAppContext, undo: f32) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    let mut config = Config::default();
    config.rail.undo = undo;
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, config, session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Opened { _guard: guard, handle, shell }
}

/// What the program of a Thread tells when it is up and at work. What a Thread has written is kept under its session, its pane and its folder, so each pane has a folder and a session of its
/// own.
fn told(pane: u32) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: format!("/w/rail-offers/{pane}"), ready: true, session: Some(format!("rail-offers-test-{pane}")) },
        Event::User { text: "do it".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
    ]
}

/// The agent asks which of two databases, and takes words of the person's own for the answer as well when `free`.
fn asks_which(id: u64, free: bool) -> Vec<Event> {
    vec![Event::Ask {
        id,
        what: AskKind::Question,
        title: "Which database?".into(),
        details: Vec::new(),
        offers: vec!["Postgres".into(), "SQLite".into()],
        shape: Shape { free: free.then(|| "Other".to_string()), ..Shape::default() },
    }]
}

/// The agent asks leave to run a command, and offers three answers.
fn asks_leave(id: u64) -> Vec<Event> {
    vec![Event::Ask {
        id,
        what: AskKind::Permission,
        title: "cargo".into(),
        details: vec![Detail::Output("$ cargo test".into())],
        offers: vec!["Allow once".into(), "Allow always".into(), "Reject".into()],
        shape: Shape::default(),
    }]
}

/// The pane is made in a tab of its own, and its program tells these.
fn begin(cx: &mut TestAppContext, o: &Opened, pane: u32, events: Vec<Event>) {
    o.handle
        .update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, cx| ws.thread_for_test(pane, &events, window, cx))))
        .expect("the window is open");
    cx.run_until_parked();
}

/// The pane's program tells more, and the pane says that it changed.
fn hear(cx: &mut TestAppContext, o: &Opened, pane: u32, events: Vec<Event>) {
    o.shell.update(cx, |shell, cx| {
        let terminal = shell.local().read(cx).terminal_of(pane).expect("the pane is there");
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&events, cx);
            cx.notify();
        });
    });
    cx.run_until_parked();
}

/// The queue of asks is put in order, which is when the shell comes to know what is asked.
fn sync(cx: &mut TestAppContext, o: &Opened) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.sync_asks(window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The card of the agent in `pane` is opened, as a press on its tile does it, and the rail is put in order with what it shows.
fn show(cx: &mut TestAppContext, o: &Opened, pane: u32) {
    o.handle
        .update(cx, |_, window, cx| {
            o.shell.update(cx, |shell, cx| {
                shell.rail_card = Some((None, pane));
                shell.refresh_rail(window, cx);
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
}

/// What the card in the rail has of choices now: the question over them and the words of each.
fn choices(cx: &mut TestAppContext, o: &Opened) -> Option<(Option<String>, Vec<String>)> {
    o.shell.read_with(cx, |shell, cx| {
        let state = shell.rail.state.read(cx);
        state.card.as_ref().and_then(|card| card.menu.as_ref()).map(|menu| (menu.question.clone(), menu.options.clone()))
    })
}

/// A press on the choice at `at` of the card of the agent in `pane`, as the card's row says it.
fn press(cx: &mut TestAppContext, o: &Opened, pane: u32, at: usize) {
    let event = RailEvent::Answer((None, pane), at);
    o.handle
        .update(cx, |_, window, cx| {
            o.shell.update(cx, |shell, cx| {
                let state = shell.rail.state.clone();
                shell.on_rail(&state, &event, window, cx);
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
}

/// The words are typed on the card of the agent in `pane` and sent, as the card's field does it.
fn reply(cx: &mut TestAppContext, o: &Opened, pane: u32, words: &str) {
    let event = RailEvent::Reply((None, pane), words.to_string());
    o.handle
        .update(cx, |_, window, cx| {
            o.shell.update(cx, |shell, cx| {
                let state = shell.rail.state.clone();
                shell.on_rail(&state, &event, window, cx);
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
}

/// Whether the queue holds a question of the pane.
fn waits(cx: &mut TestAppContext, o: &Opened, pane: u32) -> bool {
    o.shell.read_with(cx, |shell, _| shell.asks.of_pane(&(None, pane)).is_some())
}

/// What the Thread in `pane` was told since it was made, as the program reads it.
fn said_to(cx: &mut TestAppContext, o: &Opened, pane: u32) -> Vec<Input> {
    let written = o.shell.read_with(cx, |shell, cx| shell.local().read(cx).terminal_of(pane).expect("the pane is there").read(cx).written_bytes());
    written
        .iter()
        .filter_map(|chunk| {
            let text = String::from_utf8_lossy(chunk).into_owned();
            let (_, json) = text.split_once(';')?;
            crate::chat::input_of(json.trim_end_matches('\u{7}'))
        })
        .collect()
}

/// What the rail's voice says now, if it says anything.
fn voice(cx: &mut TestAppContext, o: &Opened) -> Option<String> {
    o.shell.read_with(cx, |shell, _| shell.voice.describe())
}

#[gpui_kit::test]
fn the_card_of_a_thread_that_asks_a_question_has_its_choices_to_press(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx, 0.0);
    begin(cx, &o, FIRST, told(FIRST));
    hear(cx, &o, FIRST, asks_which(11, false));
    sync(cx, &o);
    show(cx, &o, FIRST);
    let (question, options) = choices(cx, &o).expect("the card has the choices that the agent offered");
    assert_eq!(question.as_deref(), Some("Which database?"));
    assert_eq!(options, ["Postgres", "SQLite"], "the Thread's own rows in the agent's order");
}

/// What a program under the Thread draws on its own screen, a line at a time, as it does for a person who looks at the screen and not at the Thread.
fn draws(cx: &mut TestAppContext, o: &Opened, pane: u32, text: &str) {
    o.shell.update(cx, |shell, cx| {
        let terminal = shell.local().read(cx).terminal_of(pane).expect("the pane is there");
        terminal.update(cx, |terminal, cx| terminal.note_quiet_line(text, cx));
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_choices_that_the_thread_tells_are_the_card_whatever_the_program_under_it_draws(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx, 0.0);
    begin(cx, &o, FIRST, told(FIRST));
    // The screen under the Thread has a list of its own for the same question, in words that are not the Thread's, and a list that a card could read.
    let screen = "Which database?\n❯ 1. Postgres on the screen\n  2. SQLite on the screen\n  Enter to select";
    draws(cx, &o, FIRST, screen);
    let seen = o.shell.read_with(cx, |shell, cx| shell.local().read(cx).pane_screen_marked(FIRST, cx)).unwrap_or_default();
    assert!(crate::menu::find(&seen).is_some(), "the screen is one that a menu can be read from: {seen:?}");
    hear(cx, &o, FIRST, asks_which(11, false));
    sync(cx, &o);
    show(cx, &o, FIRST);
    let (_, options) = choices(cx, &o).expect("the card has choices");
    assert_eq!(options, ["Postgres", "SQLite"], "the Thread's own rows, and not the rows that its program drew");
    press(cx, &o, FIRST, 1);
    assert_eq!(said_to(cx, &o, FIRST), vec![Input::Answer { ask: 11, choice: Some(1) }], "the press answers the Thread's own question");
}

#[gpui_kit::test]
fn what_asks_leave_to_run_has_no_choice_made_of_it_on_the_card(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx, 0.0);
    begin(cx, &o, FIRST, told(FIRST));
    hear(cx, &o, FIRST, asks_leave(1));
    sync(cx, &o);
    show(cx, &o, FIRST);
    assert_eq!(choices(cx, &o), None, "a permission is answered in its own way, never by a row that the card made of its offers");
    press(cx, &o, FIRST, 0);
    assert!(said_to(cx, &o, FIRST).is_empty(), "nothing was told to the agent: {:?}", said_to(cx, &o, FIRST));
    assert!(waits(cx, &o, FIRST));
}

#[gpui_kit::test]
fn a_press_on_a_choice_answers_that_thread_once_and_leaves_the_other_of_the_same_name(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx, 0.0);
    begin(cx, &o, FIRST, told(FIRST));
    begin(cx, &o, SECOND, told(SECOND));
    hear(cx, &o, FIRST, asks_which(11, false));
    hear(cx, &o, SECOND, asks_which(12, false));
    sync(cx, &o);
    show(cx, &o, SECOND);
    press(cx, &o, SECOND, 1);
    assert_eq!(said_to(cx, &o, SECOND), vec![Input::Answer { ask: 12, choice: Some(1) }], "the offer of the row that was pressed, to its own question");
    assert!(said_to(cx, &o, FIRST).is_empty(), "nothing was said to the other Thread of the same name: {:?}", said_to(cx, &o, FIRST));
    assert!(waits(cx, &o, FIRST), "its question is still open");
    assert!(!waits(cx, &o, SECOND), "and the one that was answered is answered: a second answer to it is refused");
    // A second press on the card that is gone, and one on the card of the Thread that was answered, send nothing more.
    press(cx, &o, SECOND, 1);
    press(cx, &o, SECOND, 0);
    assert_eq!(said_to(cx, &o, SECOND).len(), 1, "one answer, the first: {:?}", said_to(cx, &o, SECOND));
    assert!(said_to(cx, &o, FIRST).is_empty());
}

#[gpui_kit::test]
fn a_choice_that_is_held_is_not_sent_when_the_thread_asks_something_else_by_the_end_of_the_hold(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx, 2.0);
    begin(cx, &o, FIRST, told(FIRST));
    hear(cx, &o, FIRST, asks_which(11, false));
    sync(cx, &o);
    show(cx, &o, FIRST);
    press(cx, &o, FIRST, 0);
    assert!(said_to(cx, &o, FIRST).is_empty(), "it is held, and the person can still take it back");
    // The agent goes on before the hold is over: the question is answered elsewhere and it asks another.
    let moved_on = vec![Event::Answered { id: 11, label: None, ok: true }, asks_which(12, false).remove(0)];
    hear(cx, &o, FIRST, moved_on);
    sync(cx, &o);
    cx.executor().advance_clock(Duration::from_secs(3));
    cx.run_until_parked();
    assert!(said_to(cx, &o, FIRST).is_empty(), "the press was for the question before: {:?}", said_to(cx, &o, FIRST));
    assert!(voice(cx, &o).is_some(), "and the person is told that it was not sent");
    assert!(waits(cx, &o, FIRST), "the question that is asked now is still open");
}

#[gpui_kit::test]
fn a_choice_that_is_held_is_not_sent_when_the_same_ask_is_told_again_in_other_words(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx, 2.0);
    begin(cx, &o, FIRST, told(FIRST));
    hear(cx, &o, FIRST, asks_which(11, false));
    sync(cx, &o);
    show(cx, &o, FIRST);
    press(cx, &o, FIRST, 0);
    // The run began again and counts from the start: ask 11 is told once more, with another question and other choices, so the queue keeps its name for
    // it and the number is the same; what was pressed was a row of the question before.
    let again = Event::Ask {
        id: 11,
        what: AskKind::Question,
        title: "Which cache?".into(),
        details: Vec::new(),
        offers: vec!["Redis".into(), "Memcached".into()],
        shape: Shape::default(),
    };
    hear(cx, &o, FIRST, vec![again]);
    sync(cx, &o);
    cx.executor().advance_clock(Duration::from_secs(3));
    cx.run_until_parked();
    assert!(said_to(cx, &o, FIRST).is_empty(), "the press was for the question before: {:?}", said_to(cx, &o, FIRST));
    assert!(voice(cx, &o).is_some(), "and the person is told that it was not sent");
    assert!(waits(cx, &o, FIRST), "the question that is asked now is still open");
}

#[gpui_kit::test]
fn a_choice_that_is_held_goes_once_when_the_hold_is_over_and_a_choice_taken_back_goes_never(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx, 2.0);
    begin(cx, &o, FIRST, told(FIRST));
    hear(cx, &o, FIRST, asks_which(11, false));
    sync(cx, &o);
    show(cx, &o, FIRST);
    press(cx, &o, FIRST, 1);
    o.handle.update(cx, |_, _, cx| o.shell.update(cx, |shell, cx| shell.take_back(cx))).expect("the window is open");
    cx.executor().advance_clock(Duration::from_secs(3));
    cx.run_until_parked();
    assert!(said_to(cx, &o, FIRST).is_empty(), "taken back: nothing is sent when its time is up");
    assert!(waits(cx, &o, FIRST));
    show(cx, &o, FIRST);
    press(cx, &o, FIRST, 0);
    cx.executor().advance_clock(Duration::from_secs(3));
    cx.run_until_parked();
    assert_eq!(said_to(cx, &o, FIRST), vec![Input::Answer { ask: 11, choice: Some(0) }]);
    assert!(!waits(cx, &o, FIRST));
}

#[gpui_kit::test]
fn words_at_a_question_of_choices_are_given_back_and_words_at_a_question_that_takes_them_are_the_answer(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx, 0.0);
    begin(cx, &o, FIRST, told(FIRST));
    begin(cx, &o, SECOND, told(SECOND));
    hear(cx, &o, FIRST, asks_which(11, false));
    hear(cx, &o, SECOND, asks_which(12, true));
    sync(cx, &o);
    show(cx, &o, FIRST);
    for words in ["SQLite", "2", "Postgres"] {
        reply(cx, &o, FIRST, words);
        assert!(said_to(cx, &o, FIRST).is_empty(), "{words:?} was taken for a choice: {:?}", said_to(cx, &o, FIRST));
        assert!(waits(cx, &o, FIRST), "{words:?} settled the question");
    }
    assert!(voice(cx, &o).is_some(), "the person is told that nothing was sent: {:?}", voice(cx, &o));
    show(cx, &o, SECOND);
    let (_, options) = choices(cx, &o).expect("the choices of the question that takes words as well");
    assert_eq!(options, ["Postgres", "SQLite"], "the row for words is the card's field");
    reply(cx, &o, SECOND, "MariaDB");
    assert_eq!(said_to(cx, &o, SECOND), vec![Input::Reply { ask: 12, text: "MariaDB".into() }], "their own words, as the answer to their own question");
    assert!(said_to(cx, &o, FIRST).is_empty());
}
