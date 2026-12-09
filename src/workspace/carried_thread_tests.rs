//! A Thread that went on with another agent and was not spoken to since, opened again (`fix179_switch_followups`, t1, b695). A quiet switch keeps the
//! pointer to the brief back until the person's first message (`quiet_switch`), so the new agent has a session that it has not written yet: its file
//! comes with the first message. A window that was closed there, or a tab that was closed there and brought back, asked the agent to go back to that
//! session, was told that it is gone (`carry_on::missing_session_note`), and left the pane a shell with a line of words, while the rows of the Thread
//! were in their file all the time (`chat_kept`). The Thread now opens as a Thread with its rows above and its pointer still waiting, in a session
//! that the new agent makes at the first message.
//!
//! Nothing here starts an agent: the catalogue of the first window is the test's own, the second window is told what a program would tell it, and
//! which sessions the agents have written is said by the test (`carry_on::sessions_on_disk`), so the folders of the person who runs it are not read.

use super::across_window_tests::{after_a_turn, comes_up, go_on_with, hear, names_the_session, pointer_state, shape, title_of};
use super::carry_on;
use super::door_tests::quiet_workspace;
use super::limit_continue_window_tests::{Scene, no_accounts};
use super::popover_kit::window;
use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::chat::{Event, How};
use crate::config::{NodeState, SavedAgent};
use crate::handoff::{self, CONTINUED};
use crate::sessions::Product;
use gpui_kit::TestAppContext;
use std::collections::BTreeMap;

/// The pane that the saved layout calls the Thread.
const SAVED_PANE: u32 = 10;

/// The Thread of Claude Code that went on with Codex and was not spoken to, as the window that is closed saved it: what the pane's program was started
/// with is the one the catalogue gives Codex.
fn saved_thread(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> SavedAgent {
    let mut saved = cx.update(|cx| scene.ws.read(cx).saved_agent_for(pane, cx)).expect("a Thread that is up is saved");
    saved.command = Product::Codex.chat(None);
    saved
}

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

/// A window that is opened over `state` with a new session server: the pane that the layout had comes back as a pane that has not begun yet.
fn opened_again(cx: &mut TestAppContext, name: &str, state: State) -> (Scene, PaneId) {
    let (guard, handle, ws) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.found = ["codex"].into_iter().map(str::to_string).collect();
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

/// The whole of what the first window kept: the Thread went on with Codex after a good turn of Claude Code, and Codex is up.
fn switched_and_up(cx: &mut TestAppContext, name: &str, session: &str) -> (Scene, PaneId) {
    let scene = after_a_turn(cx, name, How::Fine, "Arithmetic");
    let codex = go_on_with(cx, &scene, "codex");
    comes_up(cx, &scene, codex, "Codex", session);
    (scene, codex)
}

#[gpui_kit::test]
fn a_window_opened_again_before_the_first_message_brings_the_thread_back_with_its_rows_and_its_pointer(cx: &mut TestAppContext) {
    let _store = no_accounts("carried-restore");
    let saved = {
        let (scene, codex) = switched_and_up(cx, "carried-restore", "carried-restore-codex");
        assert!(pointer_state(cx, &scene, codex).0.is_some(), "the switch was a quiet one: the pointer waits for the first words");
        saved_thread(cx, &scene, codex)
    };
    assert_eq!(saved.session.as_deref(), Some("carried-restore-codex"), "the window saved the session that Codex said");
    // Codex has not written the session: its file comes with the first message.
    let _disk = carry_on::sessions_on_disk(&[]);
    let (scene, pane) = opened_again(cx, "carried-restore-again", layout(saved));

    let line = started_with(cx, &scene, pane).expect("the pane starts Codex again, and is not left a shell with a line of words");
    assert!(line.contains(" acp ") && line.contains("\"Codex\""), "it is the Thread of Codex: {line}");
    assert!(!line.contains("--resume"), "and it is not sent to a session that is not there: {line}");

    // The program says hello with a session of its own, as a program that starts does.
    hear(cx, &scene, pane, &[Event::Reset]);
    comes_up(cx, &scene, pane, "Codex", "carried-restore-codex-new");
    let note = format!("note: {CONTINUED}Codex \u{b7} Everything");
    assert_eq!(
        shape(cx, &scene, pane),
        ["asked: 17 times 23", "said: 391", "end", note.as_str(), "card"],
        "the rows of the Thread are there, with the note of the switch and the card of the pointer, and nothing that the new agent said"
    );
    assert_eq!(title_of(cx, &scene, pane).as_deref(), Some("Arithmetic"), "and so is the title");
    let waits = pointer_state(cx, &scene, pane).0;
    assert!(waits.as_deref().is_some_and(|prelude| handoff::pointer_of_prelude(prelude).is_some()), "the pointer still waits for the first words: {waits:?}");
}

#[gpui_kit::test]
fn a_tab_that_was_closed_before_the_first_message_is_brought_back_as_a_thread_with_its_rows(cx: &mut TestAppContext) {
    let _store = no_accounts("carried-reopen");
    let (scene, codex) = switched_and_up(cx, "carried-reopen", "carried-reopen-codex");
    assert!(pointer_state(cx, &scene, codex).0.is_some(), "the switch was a quiet one: the pointer waits for the first words");
    let _disk = carry_on::sessions_on_disk(&[]);
    // A second tab is opened first, so that the window keeps one; then the Thread's tab is closed and brought back.
    cx.update_window(scene.handle, |_, window, cx| {
        scene.ws.update(cx, |ws, cx| {
            // Mended to the NEW fact (`closed_tab_keep_secs`): a closed tab whose programs the server keeps comes back with the same programs and starts nothing (`closed_tab_kept_tests`);
            // this is the way back of a tab that has no program alive to take back, which is what the key at 0 makes.
            ws.config.closed_tab_keep_secs = 0;
            ws.open_tab(None, None, window, cx);
            ws.request_close_tab(0, window, cx);
            ws.reopen_closed_tab(0, window, cx);
        })
    })
    .expect("the window is open");
    cx.run_until_parked();
    // Mended to the new fact (`ClosedTab::at`): the tab comes back where it stood, the first of the two, and not at the end of the row.
    let back = cx.update(|cx| scene.ws.read(cx).tabs.first().expect("the tab is back").focused);

    let line = started_with(cx, &scene, back).expect("the pane starts Codex again");
    assert!(line.contains(" acp ") && line.contains("\"Codex\""), "it is the Thread of Codex: {line}");
    assert!(!line.contains("--resume"), "and it is not sent to a session that is not there: {line}");

    hear(cx, &scene, back, &[Event::Reset]);
    comes_up(cx, &scene, back, "Codex", "carried-reopen-codex-new");
    let note = format!("note: {CONTINUED}Codex \u{b7} Everything");
    assert_eq!(shape(cx, &scene, back), ["asked: 17 times 23", "said: 391", "end", note.as_str(), "card"], "the rows are above the new session");
    assert_eq!(title_of(cx, &scene, back).as_deref(), Some("Arithmetic"), "with the title");
    let waits = pointer_state(cx, &scene, back).0;
    assert!(waits.as_deref().is_some_and(|prelude| handoff::pointer_of_prelude(prelude).is_some()), "and the pointer waits: {waits:?}");
}

#[gpui_kit::test]
fn a_thread_whose_first_message_was_sent_keeps_the_note_of_a_session_that_is_gone(cx: &mut TestAppContext) {
    // The person spoke to Codex, so the session was written once and is gone now: that is a lost session, and there is no brief left to carry. The
    // pane is the Thread of an agent that did not open, with the card that a start by hand has (`restart_truth_tests`; before `build288_restart_tells_the_truth` it
    // was a shell with one line, which is the old fact this pin was written to), and no blank session of the agent is begun in its place.
    let _store = no_accounts("carried-spoke");
    let saved = {
        let (scene, codex) = switched_and_up(cx, "carried-spoke", "carried-spoke-codex");
        let prelude = pointer_state(cx, &scene, codex).0.expect("the pointer waits");
        hear(
            cx,
            &scene,
            codex,
            &[
                Event::User { text: format!("{prelude}\n\nand 17 times 29?"), queued: false, files: Vec::new() },
                Event::Started,
                Event::Said { text: "493".into(), fresh: true },
                Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
            ],
        );
        names_the_session(cx, &scene, codex, "Multiplying");
        saved_thread(cx, &scene, codex)
    };
    let _disk = carry_on::sessions_on_disk(&[]);
    let (scene, pane) = opened_again(cx, "carried-spoke-again", layout(saved));
    assert_eq!(started_with(cx, &scene, pane), None, "nothing is started for a session that was written and is gone");
}

#[gpui_kit::test]
fn a_thread_that_begins_a_session_of_its_own_is_not_told_that_a_session_is_gone_when_its_program_ends_early(cx: &mut TestAppContext) {
    // A pane that goes back to a session and ends before it is up stays as the Thread of an agent that did not open (`carry_on_pending` is put down; until
    // `build288_restart_tells_the_truth` it was thrown away for a shell and a line that said the session is gone). This pane is going back to none: when its
    // program ends before it is up, the Thread says that, as any Thread that fails to start does, and keeps its rows.
    let _store = no_accounts("carried-ends");
    let saved = {
        let (scene, codex) = switched_and_up(cx, "carried-ends", "carried-ends-codex");
        saved_thread(cx, &scene, codex)
    };
    let _disk = carry_on::sessions_on_disk(&[]);
    let (scene, pane) = opened_again(cx, "carried-ends-again", layout(saved));
    let who = "Codex".to_string();
    hear(cx, &scene, pane, &[Event::Reset, Event::Hello { who, cwd: "/tmp".into(), ready: false, session: None }, Event::Over]);
    let kept = cx.update(|cx| scene.ws.read(cx).panes[&pane].terminal.read(cx).chat().map(|log| (log.over, log.ready)));
    assert_eq!(kept, Some((true, false)), "the Thread stays, ended, and is not turned into a shell");
}

fn thread_of(who: Product, session: &str, command: Option<&str>) -> SavedAgent {
    SavedAgent { product: Some(who), agent: who.name().to_string(), command: command.map(str::to_string), session: Some(session.to_string()), chat: true, ..SavedAgent::default() }
}

fn decided(saved: &SavedAgent, written: bool, waits: bool) -> carry_on::WhatToDo {
    carry_on::decide_with_rows(saved, |_| true, |_, _| written, |_| waits)
}

#[test]
fn a_session_that_is_not_written_and_whose_pointer_waits_begins_a_session_of_its_own_for_every_agent_that_has_a_chat() {
    for &product in Product::all() {
        let Some(own) = product.chat(None) else { continue };
        assert_eq!(
            decided(&thread_of(product, "s-1", None), false, true),
            carry_on::WhatToDo::Fresh { command: own, session: "s-1".to_string(), label: product.name().to_string() },
            "{product:?}: a new session of the agent, which is the Thread's own, and the id that the rows were kept under"
        );
    }
}

#[test]
fn the_words_that_the_thread_was_started_with_stay_and_the_session_is_not_asked_for() {
    let started = "\"$CURSIO_BIN\" acp --name \"Codex\" --tools panes -- npx -y @agentclientprotocol/codex-acp@2.3.0";
    let carry_on::WhatToDo::Fresh { command, .. } = decided(&thread_of(Product::Codex, "s-1", Some(started)), false, true) else { panic!("a new session") };
    assert!(command.contains("acp --name \"Codex\"") && !command.contains("--resume") && !command.contains("s-1"), "{command}");
}

#[test]
fn a_session_that_was_spoken_to_and_is_gone_is_still_gone() {
    // No pointer waits: the person's first message was sent, the session was written, and it is not there any more. The note, as before.
    let saved = thread_of(Product::Codex, "s-2", None);
    match decided(&saved, false, false) {
        carry_on::WhatToDo::MissingSession { label, session, note } => {
            assert_eq!((label.as_str(), session.as_str()), ("Codex", "s-2"));
            assert_eq!(note, carry_on::missing_session_note("Codex", "s-2"));
        }
        other => panic!("a lost session is said to be lost: {other:?}"),
    }
}

#[test]
fn the_agents_own_screen_is_never_started_blank() {
    let mut screen = thread_of(Product::Codex, "s-3", None);
    screen.chat = false;
    assert!(matches!(decided(&screen, false, true), carry_on::WhatToDo::MissingSession { .. }), "a pointer that waits belongs to a Thread");
}

#[test]
fn a_session_that_is_there_is_gone_back_to_whatever_waits() {
    let saved = thread_of(Product::Codex, "s-4", None);
    let expected = Product::Codex.chat(Some("s-4")).expect("a command");
    assert_eq!(decided(&saved, true, true), carry_on::WhatToDo::Chat { command: expected, session: "s-4".to_string(), label: "Codex".to_string() });
}

#[test]
fn what_is_missing_stays_missing() {
    let saved = thread_of(Product::Codex, "s-5", None);
    let no_binary = carry_on::decide_with_rows(&saved, |_| false, |_, _| false, |_| true);
    assert!(matches!(no_binary, carry_on::WhatToDo::MissingCommand { .. }), "a program that is not here is not started: {no_binary:?}");
    let mut unknown = thread_of(Product::Codex, "s-5", None);
    unknown.session = None;
    assert!(matches!(decided(&unknown, false, true), carry_on::WhatToDo::GuessOnly { .. }), "a Thread that never said a session is not guessed");
}

#[test]
fn the_rows_that_a_session_has_are_asked_only_for_a_session_that_is_not_written() {
    // The look at the kept rows reads a file: it is made only where it can change the answer.
    let saved = thread_of(Product::Codex, "s-6", None);
    let asked = std::cell::Cell::new(0);
    let _ = carry_on::decide_with_rows(&saved, |_| true, |_, _| true, |_| {
        asked.set(asked.get() + 1);
        true
    });
    assert_eq!(asked.get(), 0, "a session that is there is gone back to without a look at the rows");
}
