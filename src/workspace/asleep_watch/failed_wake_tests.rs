//! The window's side of a wake that found no session (`new_thread_with_brief`): `New Thread` on the card of a Thread that could not go back to its session puts a new Thread of the
//! same agent in its place, with a brief of the old rows kept back for the person's first words, and says nothing to the agent by itself. The panes are stand-ins on GPUI's test
//! platform (nothing is spawned); the card's text and offers are `thread_states::ended`'s tests, the brief's text is `handoff`'s.

use crate::chat::{Event, How, Item};
use crate::chat_ui::ChatEvent;
use crate::testkit::steps::with;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use crate::workspace::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// What a Thread of Claude Code is configured to be in these tests: a stand-in, never `npx`, never the real agent.
const STAND_IN: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- /tmp/standin-claude-acp";

/// A Thread that did its work, was let go of while it was quiet, and could not come back: the agent no longer has the session.
fn slept_and_lost(session: &str) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Wakeable { can: true },
        Event::Hello { who: "Claude Code".into(), cwd: "/tmp/project".into(), ready: true, session: Some(session.into()) },
        Event::User { text: "Fix the build".into(), queued: false, files: Vec::new() },
        Event::Said { text: "The build is green again.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "Done".into(), secs: 3 },
        Event::Asleep { on: true },
        Event::Asleep { on: false },
        Event::Hello { who: "Claude Code".into(), cwd: "/tmp/project".into(), ready: false, session: Some(session.into()) },
        Event::Note { text: "no session: Resource not found: session not found".into(), bad: true },
        Event::Over,
    ]
}

/// A window with one tab and one pane in it, `pane`, a Thread of Claude Code that was told `told`. Nothing of it is started.
fn scene(cx: &mut TestAppContext, pane: PaneId, told: Vec<Event>) -> Scene {
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.agents.push(crate::config::AgentConfig { name: "Claude Code".to_string(), command: STAND_IN.to_string() });
        tab_of(&mut ws, &[pane], "failed-wake", window, cx);
        ws.active = 0;
        ws.panes[&pane].terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        // The folder of the pane is told by the server once the program runs, and the stand-in server tells none.
        ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.cwd = Some(std::path::PathBuf::from("/tmp/project")));
        // The Thread has its view, as it has once the window has heard the pane say that it holds one.
        ws.chat_changed(pane, window, cx);
        ws
    })
}

/// The press on `New Thread` of the card, as the view says it to the window.
fn press_new_thread(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) {
    cx.update(|cx| {
        let chat = workspace.read(cx).panes[&pane].chat.clone().expect("the Thread has its view");
        chat.update(cx, |_, cx| cx.emit(ChatEvent::NewChat));
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn new_thread_on_a_session_that_is_gone_waits_with_a_brief_for_the_persons_first_words_and_says_nothing_by_itself(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 98, slept_and_lost("s-old"));
    with(cx, handle, &workspace, |ws, window, cx| {
        // What the person had begun in the field of the old Thread goes on with the new one.
        let chat = ws.panes[&98].chat.clone().expect("the Thread has its view");
        chat.update(cx, |chat, cx| chat.add_text("and then the docs", window, cx));
    });
    press_new_thread(cx, &workspace, 98);
    with(cx, handle, &workspace, |ws, _window, cx| {
        let new = ws.tabs[0].focused;
        assert_ne!(new, 98, "a new pane took the place of the Thread");
        assert!(!ws.panes.contains_key(&98) && ws.panes.len() == 1, "and the old one is let go of");
        let terminal = ws.panes[&new].terminal.read(cx);
        let command = terminal.initial_command().unwrap_or_default().to_string();
        assert!(command.contains("acp --name \"Claude Code\"") && command.contains("/tmp/standin-claude-acp") && command.ends_with('\r'), "the same agent: {command}");
        assert!(!command.contains("--resume") && !command.contains("s-old"), "and a NEW session, not the one the agent has lost: {command}");
        // The brief waits in front of the person's next message, with the card of its pointer in the Thread.
        let waiting = terminal.pending_pointer().expect("the brief of the old Thread waits for the person's first words");
        assert!(waiting.contains("Fix the build") && waiting.contains("The build is green again."), "{waiting}");
        assert!(waiting.contains("s-old"), "and says which session it came from: {waiting}");
        let log = terminal.chat().expect("the new pane is a Thread");
        let said_to_the_agent: Vec<&Item> = log.items.iter().filter(|item| matches!(item, Item::User { .. })).collect();
        assert_eq!(said_to_the_agent.len(), 1, "nothing but the card of the pointer: no turn was begun by the window ({said_to_the_agent:?})");
        assert!(log.working.is_none() && log.items.facts().queued_users == 0, "and nothing is at work or waits to be said");
        // What was begun in the field stays in the field of the new Thread, unsent.
        let draft = ws.panes[&new].chat.as_ref().map(|chat| chat.read(cx).draft(cx)).unwrap_or_default();
        assert_eq!(draft, "and then the docs");
    });
}

#[gpui_kit::test]
fn a_thread_with_nothing_asked_in_it_begins_blank_as_it_always_did(cx: &mut TestAppContext) {
    let told = vec![
        Event::Reset,
        Event::Hello { who: "Claude Code".into(), cwd: "/tmp/project".into(), ready: false, session: Some("s-gone".into()) },
        Event::Note { text: "no session: Resource not found: session not found".into(), bad: true },
        Event::Over,
    ];
    let (_guard, handle, workspace) = scene(cx, 99, told);
    press_new_thread(cx, &workspace, 99);
    with(cx, handle, &workspace, |ws, _window, cx| {
        let new = ws.tabs[0].focused;
        assert_ne!(new, 99, "the new Thread took its place");
        let terminal = ws.panes[&new].terminal.read(cx);
        assert_eq!(terminal.pending_pointer(), None, "there is nothing to go on from");
        assert!(terminal.chat().is_some_and(|log| log.items.iter().all(|item| !matches!(item, Item::User { .. }))), "and no card of a pointer");
        assert!(!terminal.initial_command().unwrap_or_default().contains("s-gone"), "a NEW session");
    });
}
