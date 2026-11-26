//! `Copy diagnostics` (b2577) in a window: the one text goes on the clipboard and the window says so, the text names the pane that has the keyboard and says whether the keyboard
//! is in it, what the agents said and the end of a program are noted by the agent's key and never by its words, and every key that reaches a window is counted and none is stopped.
use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{drawn, window};
use super::*;
use crate::diary::{self, Event};
use crate::palette::Command;
use gpui_kit::{ClipboardItem, Keystroke, TestAppContext};
use std::{cell::RefCell, rc::Rc};

fn told(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (Rc<RefCell<Vec<String>>>, gpui_kit::Subscription) {
    let heard = Rc::new(RefCell::new(Vec::<String>::new()));
    let ears = heard.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(words) = event {
                ears.borrow_mut().push(words.clone());
            }
        })
    });
    (heard, listening)
}

fn clipboard(cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
}

/// What a program that began a conversation with `who` would have told: the pane shows a Thread.
fn a_conversation(pane: PaneId, who: &str) -> [crate::chat::Event; 2] {
    [
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: who.into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("diagnostics-test-{pane}")) },
    ]
}

/// A window with one tab of the panes `ids`, the first of which is a Thread of `who` where that is said.
fn scene(cx: &mut TestAppContext, ids: &[PaneId], thread: Option<(PaneId, &str)>) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, Entity<Workspace>) {
    diary::clear();
    let ids = ids.to_vec();
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &ids, "one", window, cx);
        ws
    });
    if let Some((pane, who)) = thread {
        let terminal = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone());
        terminal.update(cx, |terminal, cx| terminal.hears(&a_conversation(pane, who), cx));
        cx.run_until_parked();
    }
    (guard, handle, workspace)
}

/// The text that `Copy diagnostics` puts on the clipboard.
fn copied(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, workspace: &Entity<Workspace>) -> String {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.copy_diagnostics(window, cx))).unwrap();
    clipboard(cx).expect("the text was copied")
}

fn line_of<'a>(text: &'a str, start: &str) -> &'a str {
    text.lines().find(|line| line.starts_with(start)).unwrap_or_else(|| panic!("no line that starts {start:?} in {text}"))
}

#[gpui_kit::test]
fn the_text_goes_on_the_clipboard_once_and_the_window_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, &[41], None);
    let (heard, _listening) = told(cx, &workspace);
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("what I copied".to_string())));
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::CopyDiagnostics, window, cx))).unwrap();
    let text = clipboard(cx).expect("copied");
    assert!(text.starts_with(&crate::version_info::copy_line()), "the first line is the version line: {text}");
    assert!(line_of(&text, "Window:").ends_with("1 tab, 1 pane"), "{text}");
    assert!(line_of(&text, "Keyboard:").starts_with("Keyboard: tab 1, pane 41, "), "{text}");
    assert_eq!(*heard.borrow(), [tr!("Copied the diagnostics")], "and the window says so, once");
    assert!(workspace.read_with(cx, |ws, _| ws.palette.is_none()), "no list was opened");
}

#[gpui_kit::test]
fn the_palette_finds_it_by_its_own_words_and_return_copies_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, &[41], None);
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("what I copied".to_string())));
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_one("copy diagnostics", window, cx))).unwrap();
    drawn(cx, handle, "palette-");
    assert_eq!(clipboard(cx).as_deref(), Some("what I copied"), "opening the list copies nothing");
    handle.update(cx, |_, window, cx| window.dispatch_keystroke(Keystroke::parse("enter").expect("a key"), cx)).expect("the window is open");
    cx.run_until_parked();
    assert!(clipboard(cx).is_some_and(|text| text.starts_with(&crate::version_info::copy_line())), "the pick of its row copied the text");
    assert!(workspace.read_with(cx, |ws, _| ws.palette.is_none()), "the list is put away by the pick");
}

#[gpui_kit::test]
fn it_is_a_command_with_no_key_and_no_list_and_it_is_in_the_one_search(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = scene(cx, &[41], None);
    assert_eq!(Command::ALL.iter().filter(|command| **command == Command::CopyDiagnostics).count(), 1);
    assert_eq!(Command::CopyDiagnostics.shortcut(), None);
    assert_eq!(Command::CopyDiagnostics.key_id(), None, "it has no key of its own to change");
    assert!(!Command::CopyDiagnostics.opens_a_list(), "a pick runs it");
    let entries = workspace.read_with(cx, |ws, cx| ws.palette_entries(cx));
    assert!(entries.iter().any(|entry| entry.choice == crate::palette::Choice::Command(Command::CopyDiagnostics)), "a row of the one search");
}

#[gpui_kit::test]
fn the_text_says_where_the_keyboard_really_is(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, &[41, 42], None);
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.focus_current(window, cx))).unwrap();
    cx.run_until_parked();
    let text = copied(cx, handle, &workspace);
    assert!(line_of(&text, "Keyboard:").starts_with("Keyboard: tab 1, pane 41, ") && line_of(&text, "Keyboard:").ends_with(", in the pane"), "{text}");
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_one("", window, cx))).unwrap();
    drawn(cx, handle, "palette-");
    let text = copied(cx, handle, &workspace);
    assert!(line_of(&text, "Keyboard:").contains(", in no pane "), "a list that was opened has the keyboard, and the pane that the tab names is not where it is: {text}");
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_palette(window, cx))).unwrap();
    cx.run_until_parked();
    let text = copied(cx, handle, &workspace);
    assert!(line_of(&text, "Keyboard:").ends_with(", in the pane"), "put away, it gives the keyboard back: {text}");
    let moves: Vec<_> = diary::entries().into_iter().filter(|entry| matches!(entry.event, Event::Seat(_))).collect();
    assert!(moves.len() >= 3, "the keyboard going to the pane, out of it and back is noted: {moves:?}");
}

#[gpui_kit::test]
fn a_pane_with_a_thread_of_an_agent_is_told_by_the_agents_key(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, &[41], Some((41, "Claude")));
    let text = copied(cx, handle, &workspace);
    assert!(line_of(&text, "Keyboard:").contains("pane 41, a Thread with claude, "), "{text}");
}

/// The server says how the agent in the pane is, as it does when a hook or an engine reports: the word is set and the window is told (`Incoming::Info`).
fn says(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, state: crate::wire::AgentState, agent: &str, words: &str) {
    let terminal = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone());
    terminal.update(cx, |terminal, cx| {
        let was = terminal.status.as_ref().map(|status| status.state);
        terminal.status = Some(crate::wire::PaneStatus {
            state,
            message: Some(words.to_string()),
            serial: 1,
            task: Some(words.to_string()),
            activity: Some(words.to_string()),
            agent: Some(agent.to_string()),
            subagents: Vec::new(),
            session: Some(words.to_string()),
            doing: None,
        });
        cx.emit(TerminalEvent::Status { was });
        cx.notify();
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn what_an_agent_says_and_the_end_of_a_program_are_noted_by_the_key_and_never_by_the_words(cx: &mut TestAppContext) {
    const SECRET: &str = "sentinel-secret-words-4417";
    let (_guard, handle, workspace) = scene(cx, &[51, 52], Some((52, "Claude")));
    says(cx, &workspace, 51, crate::wire::AgentState::Working, SECRET, SECRET);
    says(cx, &workspace, 52, crate::wire::AgentState::Waiting, "Claude Code", SECRET);
    says(cx, &workspace, 52, crate::wire::AgentState::Done, "Claude Code", SECRET);
    let terminal = cx.update(|cx| workspace.read(cx).panes[&52].terminal.clone());
    terminal.update(cx, |_, cx| cx.emit(TerminalEvent::Exited(3)));
    cx.run_until_parked();
    let text = copied(cx, handle, &workspace);
    for line in ["an agent in pane 51: working", "claude in pane 52: waiting", "claude in pane 52: done", "claude in pane 52 ended with code 3"] {
        assert!(text.lines().any(|found| found.ends_with(line)), "{line:?} is not in {text}");
    }
    assert!(!text.contains(SECRET) && !text.to_lowercase().contains("sentinel"), "an agent's own words are never in it: {text}");
}

#[gpui_kit::test]
fn every_key_that_reaches_a_window_is_counted_once_however_often_it_is_installed_and_the_edits_of_a_line_are_counted_apart(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, &[61], Some((61, "Claude")));
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.focus_current(window, cx))).unwrap();
    cx.update(|cx| {
        diary::install(cx);
        diary::install(cx);
    });
    for key in ["h", "i", "right"] {
        handle.update(cx, |_, window, cx| window.dispatch_keystroke(Keystroke::parse(key).expect("a key"), cx)).expect("the window is open");
    }
    cx.run_until_parked();
    let (keys, edits) = diary::entries().iter().fold((0, 0), |(keys, edits), entry| match entry.event {
        Event::Keys { keys: more, edits: made } => (keys + more, edits + made),
        _ => (keys, edits),
    });
    assert_eq!(keys, 3, "three keys reached the window, however many times the counting was asked for");
    assert_eq!(edits, 2, "two of them changed the line of the Thread, and the arrow did not: {:?}", diary::entries());
    let text = copied(cx, handle, &workspace);
    assert!(text.contains("3 keys reached the window, 2 edits reached a line or a Terminal"), "{text}");
}
