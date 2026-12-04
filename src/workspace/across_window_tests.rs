//! A Thread that goes on with another agent in its own pane, through a switch made as a person makes it (`pick_agent`, the row `Agent` of the model's
//! menu), stays ONE Thread (`fix176_thread_across_agents`): one title (t1), the rows of every agent above the one it is with, each under the agent that
//! said it (t3, t4), a switch that waits for the person's next message where the last turn ended well (t7), and the folder the Thread works in (t8). The
//! pane alone is in `terminal_across_tests`, and the heads that are drawn are in `chat_ui::window_tests::thread_authors_three`.
//!
//! Nothing here starts an agent: the catalogue is the test's own (`sh` is a program that is here) and each Thread is told what a session would tell it.

use super::door_tests::{quiet_workspace, tab_of};
use super::limit_continue_window_tests::{Scene, no_accounts, own, settle, thread_now};
use super::popover_kit::window;
use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::chat::{Event, How, Item};
use crate::config::AcpAgentConfig;
use crate::handoff::{self, CONTINUED};
use gpui_kit::TestAppContext;

/// The pane that shows the first Thread.
pub(super) const PANE: PaneId = 94;

/// The agents of the scene: the one the Thread is with, and two that are here.
const AGENTS: [(&str, &str); 3] = [("Claude Code", crate::testkit::PROGRAM_HERE), ("Codex", crate::testkit::PROGRAM_HERE), ("omp", crate::testkit::PROGRAM_HERE)];

/// A window with one tab whose pane is a Thread of Claude Code in the project folder of a made home. The person asked, the agent answered, the turn ended as
/// `ended` says, and the agent named the session `title` (an OSC 2, which is what the agent's naming of its session becomes in the pane).
pub(super) fn after_a_turn(cx: &mut TestAppContext, name: &str, ended: How, title: &str) -> Scene {
    let home = TestHome::new(name);
    let project = home.project();
    let entries: Vec<AcpAgentConfig> = AGENTS.iter().map(|(agent, command)| own(agent, command)).collect();
    let folder = project.clone();
    let (guard, handle, ws) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.builtin_agents = Some(false);
        ws.config.own_acp = entries;
        // What the Mac the test runs on remembers of its own projects is not what the test is about.
        ws.projects.recents = projects::Recents::new(&[]);
        ws.projects.agents = Default::default();
        tab_of(&mut ws, &[PANE], "thread", window, cx);
        ws.active = 0;
        ws.panes[&PANE].terminal.update(cx, |terminal, _| terminal.cwd = Some(folder));
        ws
    });
    let hello = Event::Hello { who: "Claude Code".into(), cwd: project.to_string_lossy().into_owned(), ready: true, session: Some(format!("{name}-claude")) };
    let said = [
        Event::Reset,
        hello,
        Event::User { text: "17 times 23".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: "391".into(), fresh: true },
        Event::Done { how: ended, words: "done".into(), secs: 1 },
    ];
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&PANE].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&said, cx);
            terminal.title_is(title, cx);
        });
    });
    settle(cx, handle);
    assert!(cx.update(|cx| ws.read(cx).panes[&PANE].shows_chat()), "the pane shows a Thread");
    Scene { _guard: guard, handle, ws, _home: home }
}

/// A press on the row of an agent in the list of the model's menu: the Thread goes on in the same pane. The pane that it is in now.
pub(super) fn go_on_with(cx: &mut TestAppContext, scene: &Scene, agent: &str) -> PaneId {
    let pane = thread_now(cx, scene).0;
    cx.update_window(scene.handle, |_, window, cx| scene.ws.update(cx, |ws, cx| ws.pick_agent(pane, agent, false, window, cx))).unwrap();
    // The brief is made away from the window and the pane is given the new agent when it is there.
    settle(cx, scene.handle);
    settle(cx, scene.handle);
    thread_now(cx, scene).0
}

pub(super) fn hear(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, events: &[Event]) {
    cx.update(|cx| {
        let terminal = scene.ws.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
    });
    settle(cx, scene.handle);
}

/// What a program that starts says first, and then that it is ready with this session.
pub(super) fn comes_up(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, who: &str, session: &str) {
    let cwd = scene._home.project().to_string_lossy().into_owned();
    let events = [
        Event::Hello { who: who.into(), cwd: cwd.clone(), ready: false, session: None },
        Event::Hello { who: who.into(), cwd, ready: true, session: Some(session.into()) },
    ];
    hear(cx, scene, pane, &events);
}

/// The program of the pane sets its title, as an agent's naming of its session does.
pub(super) fn names_the_session(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, title: &str) {
    cx.update(|cx| {
        let terminal = scene.ws.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.title_is(title, cx));
    });
    settle(cx, scene.handle);
}

pub(super) fn title_of(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> Option<String> {
    cx.update(|cx| scene.ws.read(cx).panes[&pane].terminal.read(cx).title_now().map(str::to_string))
}

/// What waits in the pane's Thread to go in front of the person's next message, and whether the old way (the pointer said at once) was taken.
pub(super) fn pointer_state(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> (Option<String>, bool) {
    cx.update(|cx| {
        let terminal = scene.ws.read(cx).panes[&pane].terminal.read(cx);
        (terminal.pending_pointer().map(str::to_string), terminal.pointer_waits)
    })
}

/// The rows of the pane's Thread in a line each: what the person said, what an agent said, a footer, a note, and the card of a pointer.
pub(super) fn shape(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> Vec<String> {
    cx.update(|cx| {
        let log = scene.ws.read(cx).panes[&pane].terminal.read(cx).chat().expect("a Thread");
        log.items
            .iter()
            .map(|item| match item {
                Item::User { text, .. } if handoff::carried_from(text).is_some() => "card".to_string(),
                Item::User { text, .. } => format!("asked: {text}"),
                Item::Said(text) => format!("said: {text}"),
                Item::Footer { .. } => "end".to_string(),
                Item::Note { text, .. } => format!("note: {text}"),
                other => format!("{other:?}"),
            })
            .collect()
    })
}

/// The agent that said each place from which a head is wanted, in order.
pub(super) fn voices(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> Vec<(usize, String)> {
    cx.update(|cx| {
        let log = scene.ws.read(cx).panes[&pane].terminal.read(cx).chat().expect("a Thread");
        log.voice_starts().into_iter().map(|at| (at, log.author_of(at).to_string())).collect()
    })
}

#[gpui_kit::test]
fn a_thread_that_goes_on_twice_keeps_its_title_and_the_rows_of_all_three_agents_in_order(cx: &mut TestAppContext) {
    let _store = no_accounts("across-two-switches");
    let scene = after_a_turn(cx, "across-two-switches", How::Fine, "Arithmetic");
    assert_eq!(title_of(cx, &scene, PANE).as_deref(), Some("Arithmetic"));

    // The first switch, to Codex. The new pane has the Thread's title before the agent is up, and the agent's naming of its session does not take it.
    let codex = go_on_with(cx, &scene, "codex");
    assert_eq!(cx.update(|cx| scene.ws.read(cx).panes.len()), 1, "the Thread goes on in its own pane");
    assert_eq!(title_of(cx, &scene, codex).as_deref(), Some("Arithmetic"), "the title is there at once");
    comes_up(cx, &scene, codex, "Codex", "across-two-switches-codex");
    names_the_session(cx, &scene, codex, "Continue Claude Code handoff");
    assert_eq!(title_of(cx, &scene, codex).as_deref(), Some("Arithmetic"), "the pointer's name is not the Thread's");
    // The person speaks to Codex: the pointer goes in front of the words, and the window shows the words under the card that was shown already.
    let (prelude, _) = pointer_state(cx, &scene, codex);
    let prelude = prelude.expect("the pointer waits for the first words");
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
    assert_eq!(pointer_state(cx, &scene, codex).0, None, "nothing waits any more");
    names_the_session(cx, &scene, codex, "Multiplying");
    assert_eq!(title_of(cx, &scene, codex).as_deref(), Some("Arithmetic"), "a second naming does not take it either");

    // The second switch, to omp.
    let omp = go_on_with(cx, &scene, "omp");
    assert_eq!(title_of(cx, &scene, omp).as_deref(), Some("Arithmetic"));
    comes_up(cx, &scene, omp, "omp", "across-two-switches-omp");
    names_the_session(cx, &scene, omp, "Continue Codex handoff");
    assert_eq!(title_of(cx, &scene, omp).as_deref(), Some("Arithmetic"));
    let (codex_note, omp_note) = (format!("note: {CONTINUED}Codex \u{b7} Everything"), format!("note: {CONTINUED}omp \u{b7} Everything"));
    assert_eq!(
        shape(cx, &scene, omp),
        ["asked: 17 times 23", "said: 391", "end", codex_note.as_str(), "card", "asked: and 17 times 29?", "said: 493", "end", omp_note.as_str(), "card"],
        "every row of the three agents, in the order that it was said, with the card of each pointer under the note of its switch"
    );
    assert_eq!(
        voices(cx, &scene, omp),
        [(0, "Claude Code".to_string()), (3, "Codex".to_string()), (8, "omp".to_string())],
        "and each run has the agent that said it, so that the window labels each one"
    );
}

#[gpui_kit::test]
fn a_switch_after_a_good_turn_says_nothing_and_leaves_the_pointer_for_the_first_words(cx: &mut TestAppContext) {
    let _store = no_accounts("across-quiet-switch");
    let scene = after_a_turn(cx, "across-quiet-switch", How::Fine, "Arithmetic");
    let codex = go_on_with(cx, &scene, "codex");
    let (waits, said_at_once) = pointer_state(cx, &scene, codex);
    assert!(waits.as_deref().is_some_and(|prelude| handoff::pointer_of_prelude(prelude).is_some()), "the pointer waits: {waits:?}");
    assert!(!said_at_once, "and was not said to the agent");
    comes_up(cx, &scene, codex, "Codex", "across-quiet-switch-codex");
    let codex_note = format!("note: {CONTINUED}Codex \u{b7} Everything");
    assert_eq!(
        shape(cx, &scene, codex),
        ["asked: 17 times 23", "said: 391", "end", codex_note.as_str(), "card"],
        "the Thread shows the note and the card of what was carried, and nothing that the new agent said: no row of it reading the brief first"
    );
}

#[gpui_kit::test]
fn a_turn_that_was_cut_keeps_the_old_way(cx: &mut TestAppContext) {
    // A turn that ended in an error: the pointer is said at once, as it always was.
    let _store = no_accounts("across-cut-turn");
    let scene = after_a_turn(cx, "across-cut-turn", How::Failed, "Arithmetic");
    let codex = go_on_with(cx, &scene, "codex");
    assert_eq!(pointer_state(cx, &scene, codex), (None, true), "a cut turn says the pointer at once");
}

/// One scene for each test: a window holds the process's window lock until its scene is dropped, so a second scene in one test waits for the first for ever.
#[gpui_kit::test]
fn the_key_brings_the_old_way_back_for_a_turn_that_ended_well(cx: &mut TestAppContext) {
    let _store = no_accounts("across-key-on");
    let scene = after_a_turn(cx, "across-key-on", How::Fine, "Arithmetic");
    cx.update(|cx| scene.ws.update(cx, |ws, _| ws.config.handoff_starts_at_once = true));
    let codex = go_on_with(cx, &scene, "codex");
    assert_eq!(pointer_state(cx, &scene, codex), (None, true), "the key brings the old way back");
}

#[gpui_kit::test]
fn words_that_were_typed_and_not_sent_keep_the_old_way(cx: &mut TestAppContext) {
    let _store = no_accounts("across-typed");
    let scene = after_a_turn(cx, "across-typed", How::Fine, "Arithmetic");
    // Words in the field: what a person who was about to say something has (`carry_over` is what the switch takes along).
    cx.update_window(scene.handle, |_, window, cx| {
        scene.ws.update(cx, |ws, cx| {
            let chat = ws.panes[&PANE].chat.clone().expect("a Thread has its view");
            let mut carry = chat.read(cx).carry_over(cx);
            carry.0 = "and what about 29".to_string();
            chat.update(cx, |chat, cx| chat.restore_after_restart(carry, None, window, cx));
        })
    })
    .unwrap();
    settle(cx, scene.handle);
    let codex = go_on_with(cx, &scene, "codex");
    assert_eq!(pointer_state(cx, &scene, codex), (None, true), "words that wait in the field keep the old way");
}

#[gpui_kit::test]
fn an_agent_that_moves_its_own_process_does_not_move_the_threads_folder(cx: &mut TestAppContext) {
    let _store = no_accounts("across-folder");
    let scene = after_a_turn(cx, "across-folder", How::Fine, "Arithmetic");
    let omp = go_on_with(cx, &scene, "omp");
    comes_up(cx, &scene, omp, "omp", "across-folder-omp");
    let before = cx.update(|cx| scene.ws.read(cx).panes[&omp].terminal.read(cx).cwd.clone());
    assert_eq!(before.as_deref(), Some(scene._home.project().as_path()), "the Thread works in the project folder");
    // omp relocates itself to `/tmp` (the folder its session is filed in) and the server says so.
    cx.update(|cx| {
        let terminal = scene.ws.read(cx).panes[&omp].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.info_is("omp", Some("/private/tmp"), None, cx));
    });
    settle(cx, scene.handle);
    let after = cx.update(|cx| scene.ws.read(cx).panes[&omp].terminal.read(cx).cwd.clone());
    assert_eq!(after, before, "the folder of the Thread is the folder it was in");
}

/// The places that show a title, after a quiet switch that the agent named after the pointer (`fix181_agents_by_hand`, t3).
mod pointer_title_tests;

/// What the badge, the agent of the rail and the first row of the list say of a pane whose Thread went on with another agent in it (his A1062c).
mod row_identity_tests;
