//! `Continue from a summary` in the window (`build55_carry_on_summary`, p2): the palette lists it only for a Thread with a finished turn and
//! nothing at work in it, and what it does is a new session of the same agent in the same pane, with the rows of the old one above the line
//! that marks them, and the summary in the field, not sent. The panes are stand-ins on GPUI's test platform (a closed session, nothing is
//! spawned); what the new pane was told to run is what was typed into its shell.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::chat::{Event, How, Item};
use crate::palette::{Choice, Command};
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// What a Thread of Claude Code is configured to be in these tests: a stand-in, never `npx`, never the real agent.
const STAND_IN: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- /tmp/standin-claude-acp";

fn hello() -> Vec<Event> {
    vec![Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: "/tmp/project".into(), ready: true, session: Some("s-old".into()) }]
}

/// One turn that is over: what the person asked, what the agent answered, and the line that ends it.
fn turn(ask: &str, answer: &str) -> Vec<Event> {
    vec![
        Event::User { text: ask.into(), queued: false, files: Vec::new() },
        Event::Said { text: answer.into(), fresh: true },
        Event::Done { how: How::Fine, words: "Done".into(), secs: 3 },
    ]
}

/// A window with one tab and one pane in it, `pane`, a Thread of Claude Code that was told `told`. Nothing of it is started.
fn scene(cx: &mut TestAppContext, pane: PaneId, told: Vec<Event>) -> Scene {
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.agents.push(crate::config::AgentConfig { name: "Claude Code".to_string(), command: STAND_IN.to_string() });
        tab_of(&mut ws, &[pane], "carry", window, cx);
        ws.active = 0;
        ws.panes[&pane].terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        // The folder of the pane is told by the server once the program runs, and the stand-in server tells none.
        ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.cwd = Some(std::path::PathBuf::from("/tmp/project")));
        // The Thread has its view, as it has once the window has heard the pane say that it holds one.
        ws.chat_changed(pane, window, cx);
        ws
    })
}

fn with<R>(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    workspace: &Entity<Workspace>,
    run: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) -> R,
) -> R {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| run(ws, window, cx))).expect("the window is open")
}

/// Whether the palette lists the command.
fn listed(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    cx.update(|cx| workspace.read(cx).palette_entries(cx).iter().any(|entry| matches!(entry.choice, Choice::Command(Command::ContinueFromSummary))))
}

/// What was typed into the shell of the pane when it began.
fn command_of(ws: &Workspace, pane: PaneId, cx: &gpui_kit::App) -> String {
    ws.panes[&pane].terminal.read(cx).initial_command().unwrap_or_default().to_string()
}

fn draft_of(ws: &Workspace, pane: PaneId, cx: &gpui_kit::App) -> String {
    ws.panes[&pane].chat.as_ref().map(|chat| chat.read(cx).draft(cx)).unwrap_or_default()
}

fn items_of(ws: &Workspace, pane: PaneId, cx: &gpui_kit::App) -> Vec<Item> {
    ws.panes[&pane].terminal.read(cx).chat().map(|log| log.items.clone()).unwrap_or_default()
}

#[gpui_kit::test]
fn the_palette_lists_it_for_a_thread_with_a_finished_turn_and_for_no_other(cx: &mut TestAppContext) {
    // A Thread that has said nothing: nothing to carry on from.
    let (guard, _handle, empty) = scene(cx, 91, hello());
    assert!(!listed(cx, &empty), "a Thread with no turn behind it");
    drop(guard);
    // One turn over: listed.
    let (guard, _handle, done) = scene(cx, 92, [hello(), turn("Fix the build", "The build is green.")].concat());
    assert!(listed(cx, &done), "a Thread with a finished turn");
    drop(guard);
    // A turn that goes on: not listed, for the new session would cut it off.
    let (guard, _handle, busy) = scene(cx, 93, [hello(), turn("Fix the build", "The build is green."), vec![Event::User { text: "And the tests".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("Reading".into()), secs: 1 }]].concat());
    assert!(!listed(cx, &busy), "a Thread at work");
    drop(guard);
}

#[gpui_kit::test]
fn it_starts_a_new_session_of_the_same_agent_in_the_place_of_the_pane_and_puts_the_summary_in_the_field_unsent(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 94, [hello(), turn("Fix the build", "The build is green again.")].concat());
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.carry_on_here(window, cx);
        let new = ws.tabs[0].focused;
        assert_ne!(new, 94, "a new pane took the place of the Thread");
        assert!(!ws.panes.contains_key(&94), "the old one is let go of");
        assert_eq!(ws.panes.len(), 1);
        // The same agent, and a NEW session: its start line is the agent's own and goes back to nothing.
        let command = command_of(ws, new, cx);
        assert!(command.contains("acp --name \"Claude Code\"") && command.contains("/tmp/standin-claude-acp") && command.ends_with('\r'), "{command}");
        assert!(!command.contains("--resume") && !command.contains("s-old"), "{command}");
        assert_eq!(ws.panes[&new].terminal.read(cx).session(), None, "it knows no session until the agent says which");
        // The rows of the old session stay, and the line that marks them is the last of them.
        let items = items_of(ws, new, cx);
        let at = items.iter().position(|item| matches!(item, Item::Note { text, bad: false } if text == "Earlier session")).expect("the line that marks the earlier session");
        assert!(matches!(&items[0], Item::User { text, .. } if text == "Fix the build"), "{items:?}");
        assert!(items[..at].iter().any(|item| matches!(item, Item::Said(text) if text == "The build is green again.")), "{items:?}");
        assert!(!items.iter().any(|item| matches!(item, Item::User { text, .. } if text.starts_with("This is a summary"))), "the summary is not a message that was sent: {items:?}");
        // The summary is in the field, and says what the old session was.
        let draft = draft_of(ws, new, cx);
        assert!(draft.starts_with("This is a summary of an earlier session with Claude Code"), "{draft}");
        assert!(draft.contains("> Fix the build") && draft.contains("The build is green again."), "{draft}");
    });
}

#[gpui_kit::test]
fn what_was_begun_in_the_field_stays_above_the_summary(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 95, [hello(), turn("Fix the build", "Green.")].concat());
    with(cx, handle, &workspace, |ws, window, cx| {
        let chat = ws.panes[&95].chat.clone().expect("the Thread has its view");
        chat.update(cx, |chat, cx| chat.add_text("and then the docs", window, cx));
        ws.carry_on_here(window, cx);
        let new = ws.tabs[0].focused;
        let draft = draft_of(ws, new, cx);
        assert!(draft.starts_with("and then the docs\n\nThis is a summary of an earlier session"), "{draft}");
    });
}

#[gpui_kit::test]
fn a_thread_at_work_is_not_cut_off_and_says_so(cx: &mut TestAppContext) {
    let told = [hello(), turn("Fix the build", "Green."), vec![Event::User { text: "More".into(), queued: false, files: Vec::new() }, Event::Working { doing: None, secs: 1 }]].concat();
    let (_guard, handle, workspace) = scene(cx, 96, told);
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.carry_on_here(window, cx);
        assert_eq!(ws.tabs[0].focused, 96, "the pane stays");
        assert!(ws.panes[&96].note.as_ref().is_some_and(|note| note.text.contains("is at work")), "it says why");
        assert!(ws.panes.contains_key(&96) && ws.panes.len() == 1);
    });
}

#[gpui_kit::test]
fn the_text_of_a_card_stands_in_the_field_of_the_new_session_and_a_thread_with_no_rows_has_no_line_to_mark(cx: &mut TestAppContext) {
    // A Thread whose session did not load holds no rows: the text is what the agent's own file said, and there is nothing above to mark.
    let told = vec![
        Event::Reset,
        Event::Hello { who: "Claude Code".into(), cwd: "/tmp/project".into(), ready: false, session: Some("s-gone".into()) },
        Event::Note { text: "no session: Resource not found: session not found".into(), bad: true },
        Event::Over,
    ];
    let (_guard, handle, workspace) = scene(cx, 97, told);
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.carry_on_in_place(97, "This is a summary of an earlier session with Claude Code.".to_string(), window, cx);
        let new = ws.tabs[0].focused;
        assert_ne!(new, 97);
        let command = command_of(ws, new, cx);
        assert!(!command.contains("s-gone") && !command.contains("--resume"), "a NEW session, not the one that would not load: {command}");
        assert_eq!(draft_of(ws, new, cx), "This is a summary of an earlier session with Claude Code.");
        let items = items_of(ws, new, cx);
        assert!(!items.iter().any(|item| matches!(item, Item::Note { text, .. } if text == "Earlier session")), "{items:?}");
    });
}
