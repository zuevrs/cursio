//! What the shell does with the words that were typed on a card of the rail (`RailEvent::Reply`): a question that waits for an answer in words is answered once, in the Thread it is for, and
//! in no other that is called alike; words at a question that has choices are never one of them, and an approval is never made of a yes; a question that moved on is not answered by words
//! that were written for the one before; and words with no question are a message. The shell is GPUI's test platform over a session that is closed (the link is pretended up where a
//! send is the point); the panes are stand-ins whose program tells what an agent tells, nothing is started and no real agent is asked.

use super::*;
use crate::chat::{AskKind, Detail, Event, Input, Shape};
use crate::config::{Config, State};
use crate::session::Session;
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// Two Threads of one program: the same name on the rail, and a pane each.
const FIRST: u32 = 91;
const SECOND: u32 = 92;

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

fn opened(cx: &mut TestAppContext) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, Config::default(), session, State::default(), true, window, cx))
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
        Event::Hello { who: "Claude".into(), cwd: format!("/w/rail-words/{pane}"), ready: true, session: Some(format!("rail-words-test-{pane}")) },
        Event::User { text: "do it".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
    ]
}

/// The agent asks something that wants words: no choice is offered.
fn asks_name(id: u64) -> Vec<Event> {
    vec![Event::Ask { id, what: AskKind::Question, title: "Which name?".into(), details: Vec::new(), offers: Vec::new(), shape: Shape::default() }]
}

/// The agent asks which of three the person wants, to tick as many as they like, and gives a row for their own words as well (`several`), or to pick one of the three (not `several`).
fn asks_which(id: u64, several: bool) -> Vec<Event> {
    vec![Event::Ask {
        id,
        what: AskKind::Question,
        title: "Which of these do you want?".into(),
        details: Vec::new(),
        offers: vec!["ALPHA".into(), "BRAVO".into(), "CHARLIE".into()],
        shape: Shape { multi: several, free: Some("Other (type your own)".into()), ..Shape::default() },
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

/// The pane's program tells more and, before anything that watches the pane has looked at it, the words are typed on the card: what the shell still holds of the pane's question is
/// what it held a moment ago.
fn reply_as_it_changes(cx: &mut TestAppContext, o: &Opened, pane: u32, events: Vec<Event>, words: &str) {
    let event = RailEvent::Reply((None, pane), words.to_string());
    o.handle
        .update(cx, |_, window, cx| {
            o.shell.update(cx, |shell, cx| {
                let terminal = shell.local().read(cx).terminal_of(pane).expect("the pane is there");
                terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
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

/// Whether the question of the pane is one that words may answer, as the queue holds it: what the field of the card, the bar of the quick entry and the Board each read to offer a place for words.
fn takes_words(cx: &mut TestAppContext, o: &Opened, pane: u32) -> Option<bool> {
    o.shell.read_with(cx, |shell, _| shell.asks.of_pane(&(None, pane)).map(|ask| ask.free_text))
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
fn words_for_one_of_two_threads_called_alike_answer_its_question_once_and_leave_the_other(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx);
    begin(cx, &o, FIRST, told(FIRST));
    begin(cx, &o, SECOND, told(SECOND));
    hear(cx, &o, FIRST, asks_name(11));
    hear(cx, &o, SECOND, asks_name(12));
    sync(cx, &o);
    assert!(waits(cx, &o, FIRST) && waits(cx, &o, SECOND), "both want words from the person");

    reply(cx, &o, SECOND, "Ada");
    assert_eq!(said_to(cx, &o, SECOND), vec![Input::Reply { ask: 12, text: "Ada".into() }], "the words are the answer to its own question");
    assert!(said_to(cx, &o, FIRST).is_empty(), "nothing was said to the other Thread of the same name: {:?}", said_to(cx, &o, FIRST));
    assert!(waits(cx, &o, FIRST), "its question is still open");
    assert!(!waits(cx, &o, SECOND), "and the one that was answered is answered: a second answer to it is refused");
}

#[gpui_kit::test]
fn words_at_a_question_with_choices_are_given_back_and_never_taken_for_a_yes(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx);
    begin(cx, &o, FIRST, told(FIRST));
    hear(cx, &o, FIRST, asks_leave(1));
    sync(cx, &o);
    assert!(waits(cx, &o, FIRST));

    for words in ["yes", "1", "Allow once", "y"] {
        reply(cx, &o, FIRST, words);
        assert!(said_to(cx, &o, FIRST).is_empty(), "{words:?} was taken for an answer: {:?}", said_to(cx, &o, FIRST));
        assert!(waits(cx, &o, FIRST), "{words:?} settled the question");
    }
    let said = voice(cx, &o).expect("the person is told why nothing was sent");
    assert!(said.contains("choose"), "{said}");
}

#[gpui_kit::test]
fn words_at_a_choice_of_several_are_given_back_and_never_sent_as_the_empty_list_with_these_words(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx);
    begin(cx, &o, FIRST, told(FIRST));
    hear(cx, &o, FIRST, asks_which(31, true));
    sync(cx, &o);
    assert!(waits(cx, &o, FIRST));
    assert_eq!(takes_words(cx, &o, FIRST), Some(false), "no place of the rail offers a field for words at it, though its Thread has a row for them");

    // The card of the Thread sends the ticks together with the words (`Input::Pick`). The rail knows no ticks of it, and a `Reply` from here would tell the agent the empty list and these
    // words over whatever the person ticked there.
    for words in ["my own line", "1", "ALPHA", "2, 3"] {
        reply(cx, &o, FIRST, words);
        assert!(said_to(cx, &o, FIRST).is_empty(), "{words:?} was sent: {:?}", said_to(cx, &o, FIRST));
        assert!(waits(cx, &o, FIRST), "{words:?} settled the question");
    }
    let said = voice(cx, &o).expect("the person is told why nothing was sent");
    assert!(said.contains("choose"), "{said}");
}

#[gpui_kit::test]
fn words_at_a_choice_of_one_that_takes_words_as_well_are_still_its_answer(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx);
    begin(cx, &o, FIRST, told(FIRST));
    hear(cx, &o, FIRST, asks_which(32, false));
    sync(cx, &o);
    assert!(waits(cx, &o, FIRST));
    assert_eq!(takes_words(cx, &o, FIRST), Some(true), "one to pick that has a row for words of its own takes them");

    reply(cx, &o, FIRST, "my own line");
    assert_eq!(said_to(cx, &o, FIRST), vec![Input::Reply { ask: 32, text: "my own line".into() }], "one of three, or words of their own: the words are the answer, once");
    assert!(!waits(cx, &o, FIRST), "and the question is answered for every place");
}

#[gpui_kit::test]
fn words_written_for_a_question_that_was_answered_elsewhere_are_not_sent_to_the_next(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx);
    begin(cx, &o, FIRST, told(FIRST));
    hear(cx, &o, FIRST, asks_name(11));
    sync(cx, &o);
    assert!(waits(cx, &o, FIRST));
    // The Thread's own field answers the question and the agent goes on to ask another before the shell has looked at the queue again: the queue still says the first.
    let moved_on = vec![Event::Answered { id: 11, label: None, ok: true }, asks_name(12).remove(0)];
    reply_as_it_changes(cx, &o, FIRST, moved_on, "Ada");
    assert!(said_to(cx, &o, FIRST).is_empty(), "the words were for the question before: {:?}", said_to(cx, &o, FIRST));
    assert!(voice(cx, &o).is_some(), "and the person is told that they were not sent");
}

#[gpui_kit::test]
fn words_with_no_question_asked_are_a_message_to_that_thread_and_to_no_other(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx);
    begin(cx, &o, FIRST, told(FIRST));
    begin(cx, &o, SECOND, told(SECOND));
    sync(cx, &o);
    assert!(!waits(cx, &o, FIRST) && !waits(cx, &o, SECOND));

    reply(cx, &o, FIRST, "and then run the tests");
    assert_eq!(said_to(cx, &o, FIRST), vec![Input::Say { text: "and then run the tests".into(), files: Vec::new() }]);
    assert!(said_to(cx, &o, SECOND).is_empty(), "{:?}", said_to(cx, &o, SECOND));
}
