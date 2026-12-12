//! A restart that tells the truth (`build288_restart_tells_the_truth`, the study of what survives a restart). The layout that a closed window left says what each pane held, and
//! a window that opens over a NEW session server brings the Threads back from it (`carry_on`). What it could not bring back is said in the pane, as the same failure by hand says
//! it: the card of a Thread that did not open, with its ways out, and not a bare shell with one line (the session is gone, the program is not on this computer). A Thread that
//! nobody ever spoke in has no session to lose and begins anew, and says nothing. A Thread that was in a turn when the restart cut it offers to go on, for every agent, and never
//! goes on by itself.
//!
//! Nothing here starts an agent: the catalogue of the window is the test's own, the program of a pane is told what it would tell, and which sessions the agents have written
//! is said by the test (`carry_on::sessions_on_disk`), so the folders of the person who runs it are not read.

use super::across_window_tests::hear;
use super::carry_on::{self, Unstarted, WhatToDo};
use super::door_tests::{quiet_workspace, tab_of};
use super::limit_continue_window_tests::{Scene, no_accounts, settle};
use super::popover_kit::{click, drawn, window};
use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::chat::{ChatLog, Event};
use crate::chat_states::{NotBroughtBack, Why};
use crate::config::{NodeState, SavedAgent};
use crate::sessions::Product;
use gpui_kit::TestAppContext;
use std::collections::BTreeMap;

/// The pane that the saved layout calls the Thread.
const SAVED_PANE: u32 = 10;

/// What the layout of a closed window holds for a Thread of Codex: `spoken` says whether anything was ever said in it, `session` the id it held.
fn thread_of(spoken: bool, session: Option<&str>) -> SavedAgent {
    SavedAgent { product: Some(Product::Codex), agent: "Codex".to_string(), session: session.map(str::to_string), chat: true, spoken, ..SavedAgent::default() }
}

fn decided(saved: &SavedAgent, written: bool, waits: bool) -> WhatToDo {
    carry_on::decide_with_rows(saved, |_| true, |_, _| written, |_| waits)
}

fn told(events: &[Event]) -> ChatLog {
    let mut log = ChatLog::default();
    for event in events {
        log.apply(event.clone());
    }
    log
}

fn hello(ready: bool, session: Option<&str>) -> Event {
    Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready, session: session.map(str::to_string) }
}

fn asked(text: &str, queued: bool) -> Event {
    Event::User { text: text.into(), queued, files: Vec::new() }
}

// ---- what is decided, without a window ----

#[test]
fn a_thread_was_spoken_in_once_a_message_was_asked_or_it_went_back_to_a_session() {
    assert!(!carry_on::thread_spoken(&told(&[Event::Reset, hello(true, Some("s-1"))])), "up with a session that it has not written: nobody spoke");
    assert!(!carry_on::thread_spoken(&told(&[hello(true, None)])));
    assert!(carry_on::thread_spoken(&told(&[hello(true, Some("s-1")), asked("hello", false)])));
    assert!(carry_on::thread_spoken(&told(&[hello(true, Some("s-1")), asked("hello", true)])), "a message that waits in the queue was said too");
    assert!(carry_on::thread_spoken(&told(&[hello(true, Some("s-1")), Event::Resumed { loaded: false, told: 0 }])), "it went back to a session, which has what was said in it");
    assert!(carry_on::thread_spoken(&told(&[hello(false, Some("s-1"))])), "it was asked for a session and is not up yet: the session was there to ask for");
}

#[test]
fn a_thread_nobody_spoke_in_begins_anew_where_its_session_is_not_on_disk_or_was_never_told() {
    for session in [Some("gone-1"), None] {
        let action = decided(&thread_of(false, session), false, false);
        let WhatToDo::Blank { command, label } = action else { panic!("{session:?}: {action:?}") };
        assert_eq!(label, "Codex");
        assert!(command.contains(" acp ") && command.contains("\"Codex\"") && !command.contains("--resume"), "{session:?}: {command}");
    }
    // An agent of the person's own begins with its own line, without the session it never filed.
    let own = SavedAgent {
        product: None,
        agent: "Fake agent".to_string(),
        command: Some("\"$CURSIO_BIN\" acp --name \"Fake agent\" -- /bin/sh fake-agent".to_string()),
        session: None,
        chat: true,
        spoken: false,
        ..SavedAgent::default()
    };
    let WhatToDo::Blank { command, .. } = decided(&own, true, false) else { panic!("{:?}", decided(&own, true, false)) };
    assert_eq!(command, "\"$CURSIO_BIN\" acp --name \"Fake agent\" -- /bin/sh fake-agent");
}

#[test]
fn a_session_that_is_there_a_thread_that_was_spoken_in_and_a_screen_are_not_begun_anew() {
    // The session IS on disk: it is gone back to, whoever spoke.
    let WhatToDo::Chat { command, .. } = decided(&thread_of(false, Some("kept-1")), true, false) else { panic!("a session that is there is gone back to") };
    assert!(command.contains("--resume kept-1"), "{command}");
    // Spoken in, and the session gone or never told: the truth is said, and nothing is begun in its place.
    assert!(matches!(decided(&thread_of(true, Some("gone-1")), false, false), WhatToDo::MissingSession { .. }));
    assert!(matches!(decided(&thread_of(true, None), false, false), WhatToDo::GuessOnly { .. }));
    // The pointer of a Thread that went on with another agent waits in its rows: that way (`Fresh`) comes first.
    assert!(matches!(decided(&thread_of(false, Some("gone-1")), false, true), WhatToDo::Fresh { .. }));
    // A screen has no Thread to begin anew.
    let screen = SavedAgent { chat: false, ..thread_of(false, Some("gone-1")) };
    assert!(matches!(decided(&screen, false, false), WhatToDo::MissingSession { .. }));
    // A program that is not on this computer is not begun anew either: it would not start.
    assert!(matches!(carry_on::decide_with_rows(&thread_of(false, Some("gone-1")), |_| false, |_, _| false, |_| false), WhatToDo::MissingCommand { .. }));
}

#[test]
fn what_is_not_started_is_a_card_for_a_thread_and_a_line_for_a_screen_or_an_agent_that_told_no_session() {
    let gone = thread_of(true, Some("gone-1"));
    let action = decided(&gone, false, false);
    assert_eq!(
        carry_on::unstarted_of(&gone, &action),
        Some(Unstarted::Card { who: "Codex".to_string(), command: None, why: NotBroughtBack::SessionGone("gone-1".to_string()) }),
        "a Thread whose session is gone is the card of one that did not open"
    );
    let missing = carry_on::decide_with_rows(&gone, |_| false, |_, _| true, |_| false);
    assert!(
        matches!(carry_on::unstarted_of(&gone, &missing), Some(Unstarted::Card { why: NotBroughtBack::NotInstalled(_), .. })),
        "a Thread whose agent is not on this computer is the card of one that is not installed"
    );
    // A screen, and a Thread whose agent never said its session, keep the one quiet line: there is no card that fits them.
    let screen = SavedAgent { chat: false, ..gone.clone() };
    let action = decided(&screen, false, false);
    assert!(matches!(carry_on::unstarted_of(&screen, &action), Some(Unstarted::Line(note)) if note.contains("The session gone-1 is gone.")));
    let silent = thread_of(true, None);
    let action = decided(&silent, true, false);
    assert!(matches!(carry_on::unstarted_of(&silent, &action), Some(Unstarted::Line(_))));
    // Whatever starts a program leaves nothing in the pane.
    for (saved, action) in [
        (thread_of(true, Some("kept-1")), decided(&thread_of(true, Some("kept-1")), true, false)),
        (thread_of(false, Some("gone-1")), decided(&thread_of(false, Some("gone-1")), false, true)),
        (thread_of(false, Some("gone-1")), decided(&thread_of(false, Some("gone-1")), false, false)),
        (SavedAgent { chat: false, ..thread_of(true, Some("kept-1")) }, decided(&SavedAgent { chat: false, ..thread_of(true, Some("kept-1")) }, true, false)),
    ] {
        assert_eq!(carry_on::unstarted_of(&saved, &action), None, "{action:?} starts a program");
    }
}

#[test]
fn a_thread_begun_anew_is_kept_under_no_session() {
    let record = carry_on::begun_anew_record(&thread_of(false, Some("never-filed")));
    assert_eq!(record.session, None, "the id belongs to the session that was never filed");
    assert!(record.chat && !record.spoken && record.agent == "Codex", "and nothing else of the record changes: {record:?}");
}

// ---- a window opened again over the layout that a closed window left ----

/// The layout that the window left: one tab, one pane, and the agent that was in it.
fn layout(saved: SavedAgent) -> State {
    let agents = BTreeMap::from([(SAVED_PANE, saved)]);
    State {
        server_id: 999_999,
        active: 0,
        tabs: vec![TabState {
            root: NodeState::Leaf { pane: SAVED_PANE, cwd: Some("/tmp".to_string()) },
            focused: SAVED_PANE,
            name: Some("work".to_string()),
            kept_with: None,
            pinned: false,
            zoomed: None,
            marks: BTreeMap::new(),
            managers: Vec::new(),
            agents,
            floats: Vec::new(),
            panel: None,
        }],
        ..State::default()
    }
}

/// A window that is opened over `state` with a new session server: the pane that the layout had comes back as a pane that has not begun yet. `found` are the programs that this
/// computer has, for the window's own catalogue.
fn opened_again(cx: &mut TestAppContext, name: &str, state: State, found: &[&str]) -> (Scene, PaneId) {
    let found: Vec<String> = found.iter().map(|program| program.to_string()).collect();
    let (guard, handle, ws) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.found = found.into_iter().collect();
        ws.persist = true;
        ws.restore(&state, window, cx);
        ws.save_task = None;
        ws.persist = false;
        ws
    });
    let scene = Scene { _guard: guard, handle, ws, _home: TestHome::new(name) };
    let pane = cx.update(|cx| scene.ws.read(cx).tabs[0].focused);
    (scene, pane)
}

/// The line that the pane's program was started with.
fn started_with(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> Option<String> {
    cx.update(|cx| scene.ws.read(cx).panes[&pane].terminal.read(cx).initial_command().map(str::to_string))
}

/// What the pane's Thread is in, as the log says: whether it is over, whether it was ever ready, the session it holds, and whether it is the Thread of one that did not open.
fn thread_state(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> Option<(bool, bool, Option<String>, bool)> {
    cx.update(|cx| {
        let terminal = scene.ws.read(cx).panes[&pane].terminal.read(cx);
        terminal.chat().map(|log| (log.over, log.ready, log.session.clone(), crate::chat_states::did_not_open(log)))
    })
}

#[gpui_kit::test]
fn a_thread_whose_session_is_gone_comes_back_as_the_card_of_a_thread_that_did_not_open(cx: &mut TestAppContext) {
    let _store = no_accounts("restart-gone");
    let _disk = carry_on::sessions_on_disk(&[]);
    let (scene, pane) = opened_again(cx, "restart-gone", layout(thread_of(true, Some("restart-gone-1"))), &["codex"]);
    assert_eq!(started_with(cx, &scene, pane), None, "nothing is started for a session that was written and is gone");

    // The pane is the Thread of an agent that did not open, with the session it was asked for, and not a shell with a line of words.
    assert_eq!(thread_state(cx, &scene, pane), Some((true, false, Some("restart-gone-1".to_string()), true)));
    settle(cx, scene.handle);
    let card = drawn(cx, scene.handle, "chat-state-");
    assert!(card.contains(&"chat-state-card".to_string()), "the card of a Thread that did not open stands in the pane: {card:?}");
    assert!(card.contains(&"chat-state-retry".to_string()), "and has `Try again`, which goes back to the same session: {card:?}");

    // The layout still says what was here, so that a second restart before the person answers the card shows it again.
    let kept = cx.update(|cx| scene.ws.read(cx).saved_agent_for(pane, cx));
    assert_eq!(kept.as_ref().and_then(|saved| saved.session.as_deref()), Some("restart-gone-1"), "{kept:?}");
    assert!(kept.is_some_and(|saved| saved.chat && saved.spoken));
}

#[gpui_kit::test]
fn an_agent_that_is_not_on_this_computer_comes_back_as_the_card_of_one_that_is_not_installed(cx: &mut TestAppContext) {
    let _store = no_accounts("restart-missing");
    let own = SavedAgent {
        product: None,
        agent: "Fake agent".to_string(),
        command: Some("\"$CURSIO_BIN\" acp --name \"Fake agent\" -- /nonexistent/restart-truth-agent".to_string()),
        session: Some("restart-missing-1".to_string()),
        chat: true,
        ..SavedAgent::default()
    };
    let (scene, pane) = opened_again(cx, "restart-missing", layout(own), &[]);
    assert_eq!(started_with(cx, &scene, pane), None, "a program that is not there is not started");
    let ended = cx.update(|cx| scene.ws.read(cx).panes[&pane].terminal.read(cx).ended());
    assert_eq!(ended.map(|ended| ended.why), Some(Why::NotInstalled), "the Thread ended for a program that is not there");
    settle(cx, scene.handle);
    let card = drawn(cx, scene.handle, "chat-state-");
    assert!(card.contains(&"chat-state-card".to_string()), "its card stands in the pane: {card:?}");
    assert!(card.contains(&"chat-state-retry".to_string()), "with `Try again`: {card:?}");
}

#[gpui_kit::test]
fn a_thread_nobody_spoke_in_begins_anew_with_no_note_and_no_session_to_go_back_to(cx: &mut TestAppContext) {
    let _store = no_accounts("restart-blank");
    // The agent had said a session id, but nobody spoke, so the agent never wrote the session: there is none to lose.
    let _disk = carry_on::sessions_on_disk(&[]);
    let (scene, pane) = opened_again(cx, "restart-blank", layout(thread_of(false, Some("restart-blank-1"))), &["codex"]);
    let line = started_with(cx, &scene, pane).expect("a Thread that nobody spoke in is begun anew, and not left a shell");
    assert!(line.contains(" acp ") && line.contains("\"Codex\""), "it is the Thread of Codex: {line}");
    assert!(!line.contains("--resume"), "and it is not sent to a session that was never written: {line}");
    // Mended to the new fact (a Thread is shown from its first frame, `Terminal::begin_thread_view`): the pane holds the Thread of the agent that is being started, and it
    // says nothing yet: not over, not ready, no session, and not the card of a Thread that did not open.
    assert_eq!(thread_state(cx, &scene, pane), Some((false, false, None, false)), "nothing is said in the pane before the program speaks: no card, no note");
    // Mended to the new fact as well: the carry-on of a restart takes the pane's record when it starts the pane (`start_pending_carry_on_stagger`), and the Thread is up from its first
    // frame, so what the next layout says about the pane is what the Thread itself says: begun anew, under no session, and not spoken in.
    let kept = cx.update(|cx| scene.ws.read(cx).saved_agent_for(pane, cx)).expect("the Thread that is being begun anew is in the next layout until the agent says its session");
    assert_eq!(kept.session, None, "under no session: the id it held was never filed");
    assert!(kept.chat && !kept.spoken, "a Thread that nobody has spoken in: {kept:?}");
}

// ---- a turn that the restart cut ----

/// The Thread of Codex that is up in pane `pane` of a window of a test, in a turn that has not ended: what the window of a person who is waiting for an answer saves.
fn in_a_turn(cx: &mut TestAppContext, name: &str, session: &str) -> SavedAgent {
    let (_guard, handle, ws) = window(cx, quiet_workspace);
    cx.update_window(handle, |_, window, cx| {
        ws.update(cx, |ws, cx| {
            tab_of(ws, &[1], name, window, cx);
            let events = [Event::Reset, hello(true, Some(session)), asked("fix the build", false), Event::Started];
            ws.panes[&1].terminal.clone().update(cx, |terminal, cx| terminal.hears(&events, cx));
        })
    })
    .expect("the window is open");
    cx.update(|cx| ws.read(cx).saved_agent_for(1, cx)).expect("a Thread that is up is saved")
}

#[gpui_kit::test]
fn a_thread_that_was_in_a_turn_is_saved_as_one_and_so_is_one_nobody_spoke_in(cx: &mut TestAppContext) {
    let _store = no_accounts("restart-saved");
    let cut = in_a_turn(cx, "cut", "restart-saved-1");
    assert!(cut.in_turn && cut.spoken, "a turn that runs, in a Thread that was spoken in: {cut:?}");

    let (_guard, handle, ws) = window(cx, quiet_workspace);
    let (idle, begun) = cx
        .update_window(handle, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                tab_of(ws, &[1], "idle", window, cx);
                let terminal = ws.panes[&1].terminal.clone();
                terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Reset, hello(true, Some("restart-saved-2"))], cx));
                let idle = ws.saved_agent_for(1, cx);
                // The turn ends, and the Thread has been spoken in.
                terminal.update(cx, |terminal, cx| {
                    terminal.hears(&[asked("fix the build", false), Event::Started, Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 }], cx)
                });
                (idle, ws.saved_agent_for(1, cx))
            })
        })
        .expect("the window is open");
    let idle = idle.expect("a Thread that is up is saved");
    assert!(!idle.in_turn && !idle.spoken, "an idle Thread that nobody spoke in has no turn to cut and no session to lose: {idle:?}");
    let begun = begun.expect("a Thread that is up is saved");
    assert!(!begun.in_turn && begun.spoken, "a turn that ended is no turn to cut, and a Thread that was spoken in is one: {begun:?}");
}

#[gpui_kit::test]
fn a_thread_that_a_restart_cut_in_a_turn_offers_to_go_on_and_the_press_says_its_words_once(cx: &mut TestAppContext) {
    let _store = no_accounts("restart-cut");
    // The pane's server is a stand-in that is closed: what the press says is read where the window sends it, and the link is said to be up.
    let _link = crate::terminal::pretend_link_up();
    // The window that is closed: a Thread of Codex that is in the middle of a turn (the chain is the real one: what the window saves is what the next window is opened over).
    let saved = in_a_turn(cx, "cut", "restart-cut-1");
    assert!(saved.in_turn, "the layout says that the turn was running");

    // The machine was restarted: a new server, the session is on disk (the agent wrote it at the first message).
    let _disk = carry_on::sessions_on_disk(&["restart-cut-1"]);
    let (scene, pane) = opened_again(cx, "restart-cut-again", layout(saved), &["codex"]);
    let line = started_with(cx, &scene, pane).expect("the pane goes back to the session");
    assert!(line.contains("--resume restart-cut-1"), "{line}");
    let (offer, cut) = cx.update(|cx| {
        let terminal = scene.ws.read(cx).panes[&pane].terminal.read(cx);
        (terminal.continue_offer, terminal.restart_cut)
    });
    assert!(offer && cut, "the Thread that comes back is the Thread of a turn that the restart cut");

    // Nothing is offered before the agent is up and back in its session, and nothing is said by itself, ever.
    crate::chat_ui::ChatView::forget_told();
    hear(cx, &scene, pane, &[Event::Reset, hello(false, Some("restart-cut-1"))]);
    assert!(drawn(cx, scene.handle, "chat-continue").is_empty(), "an agent that is not up is not offered a go on");
    hear(cx, &scene, pane, &[hello(true, Some("restart-cut-1")), asked("fix the build", false), Event::Said { text: "I am reading the build".into(), fresh: true }, Event::Resumed { loaded: true, told: 2 }]);
    let strip = drawn(cx, scene.handle, "chat-continue");
    assert!(strip.contains(&"chat-continue-strip".to_string()) && strip.contains(&"chat-continue".to_string()), "the strip stands over the field: {strip:?}");
    assert!(crate::chat_ui::ChatView::said_so().is_empty(), "the strip offers and says nothing: {:?}", crate::chat_ui::ChatView::said_so());

    click(cx, scene.handle, "chat-continue", "chat-continue");
    let said = crate::chat_ui::ChatView::said_so();
    assert!(
        matches!(said.as_slice(), [crate::chat::Input::Say { text, files }] if text.starts_with("Continue where you stopped.") && text.contains("still running") && files.is_empty()),
        "one press says the words of going on and checking once (b2412): {said:?}"
    );
    assert!(!cx.update(|cx| scene.ws.read(cx).panes[&pane].terminal.read(cx).continue_offer), "and the offer goes with it");
}

#[gpui_kit::test]
fn a_thread_that_was_not_in_a_turn_has_no_offer_after_a_restart(cx: &mut TestAppContext) {
    let _store = no_accounts("restart-idle");
    let _disk = carry_on::sessions_on_disk(&["restart-idle-1"]);
    let (scene, pane) = opened_again(cx, "restart-idle", layout(thread_of(true, Some("restart-idle-1"))), &["codex"]);
    assert!(started_with(cx, &scene, pane).is_some_and(|line| line.contains("--resume restart-idle-1")), "the Thread goes back to its session as before");
    let (offer, cut) = cx.update(|cx| {
        let terminal = scene.ws.read(cx).panes[&pane].terminal.read(cx);
        (terminal.continue_offer, terminal.restart_cut)
    });
    assert!(!offer && !cut, "nothing was cut, so nothing is offered");
}
