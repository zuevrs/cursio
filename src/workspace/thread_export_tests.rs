//! `Copy Thread as markdown` (`chat::export` and the line of the head menu of a pane): the line is in the head menu of a Thread that has said something, beside the session's
//! own, and in no other; a press puts the document of that pane's Thread on the clipboard and says so; where the pane is gone, shows no Thread, or has had nothing said, it puts
//! nothing there. The windows are GPUI's test platform whose session is closed: nothing is spawned.

use super::first_thread_tests::opened;
use super::*;
use crate::chat::Event;
use crate::config::NewTabOpens;
use crate::testkit::PROGRAM_HERE;
use crate::workspace::menus::{PaneMenuKind, pane_menu_lines};
use crate::workspace::pane_view::HeaderMenuDo;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, ClipboardItem, TestAppContext};
use crate::testkit::steps::clipboard;

const LINE: &str = "copy-thread-markdown";

/// A window whose first tab is a Terminal and which has a Thread of Beta in a second tab. Returns the Terminal's pane and the Thread's.
pub(super) fn a_terminal_and_a_thread(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, PaneId, PaneId) {
    let (guard, handle, workspace) = opened(cx, Some(NewTabOpens::Terminal), &[("Alpha", PROGRAM_HERE), ("Beta", PROGRAM_HERE)]);
    let terminal = cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.tabs[ws.active].focused
    });
    let thread = handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                let entry = crate::catalogue::merged(&ws.config).entries.iter().find(|entry| entry.name == "Beta").cloned().expect("Beta is in the catalogue");
                let line = entry.start_line();
                ws.start_thread_tab(Some(std::env::temp_dir()), &entry, line, window, cx)
            })
        })
        .expect("the window is open")
        .expect("a Thread of Beta opens");
    (guard, handle, workspace, terminal, thread)
}

/// What the agent of the pane says to the window: the way the Thread of a pane has a conversation in it.
pub(super) fn hears(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, events: Vec<Event>) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
    });
    cx.run_until_parked();
}

fn hello() -> Event {
    Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s-1".into()) }
}

pub(super) fn conversation() -> Vec<Event> {
    vec![Event::Reset, hello(), Event::User { text: "how do I build it".into(), queued: false, files: Vec::new() }, Event::Said { text: "Run `cargo build`.".into(), fresh: true }]
}

/// The tab at `ix` in front and two frames drawn: the lines of a head menu are made for a pane that a frame has laid out (`header_menu_rows`), and the pane of a tab that is behind has
/// no place, so a test that reads them draws the tab first, and reads the lines of the panes of that tab only.
pub(super) fn show(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, ix: usize) {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.select_tab_at(ix, window, cx))).expect("the window is open");
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

pub(super) fn rows(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Vec<(String, String, HeaderMenuDo, bool)> {
    cx.update(|cx| workspace.read(cx).header_menu_rows(pane, cx))
}

pub(super) fn keys_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Vec<String> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        pane_menu_lines(PaneMenuKind::Head, ws.pane_facts(pane, PaneMenuKind::Head, cx)).groups.into_iter().flatten().map(|line| line.key).collect()
    })
}

fn put(cx: &mut TestAppContext, text: &str) {
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string(text.to_string())));
}

fn choose(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.header_menu_do(HeaderMenuDo::CopyThreadMarkdown, pane, window, cx))).expect("the window is open");
}

fn note_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Option<String> {
    cx.update(|cx| workspace.read(cx).panes[&pane].note.as_ref().map(|note| note.text.clone()))
}

#[gpui_kit::test]
fn the_head_menu_of_a_thread_that_has_said_something_has_the_line_beside_the_session_id_and_no_other_pane_has_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, terminal, thread) = a_terminal_and_a_thread(cx);
    // The Thread is the tab in front: its pane has a place and its menu has lines, and a Thread with nothing said has no document to copy.
    show(cx, handle, &workspace, 1);
    assert!(!rows(cx, &workspace, thread).is_empty(), "the pane has a place, so its menu has lines to read");
    assert!(!rows(cx, &workspace, thread).iter().any(|(_, key, _, _)| key == LINE), "a Thread with nothing said has no document to copy");
    hears(cx, &workspace, thread, conversation());
    show(cx, handle, &workspace, 1);
    let line = rows(cx, &workspace, thread).into_iter().find(|(_, key, _, _)| key == LINE).expect("the line is in the head menu of the Thread");
    // Markdown is a name, so the line spells it with a capital.
    assert_eq!((line.0.as_str(), line.2, line.3), ("Copy Thread as Markdown", HeaderMenuDo::CopyThreadMarkdown, true));
    // The lines that carry a session on stand together: the line of the document is in their group, after the session's own number.
    let keys = keys_of(cx, &workspace, thread);
    let (id, document) = (keys.iter().position(|key| key == "copy-session-id"), keys.iter().position(|key| key == LINE));
    assert!(document.is_some() && id.is_some_and(|at| Some(at + 1) == document), "{keys:?}");
    // A Terminal in front has its own menu and no Thread to copy.
    show(cx, handle, &workspace, 0);
    let terminal_keys = keys_of(cx, &workspace, terminal);
    assert!(!terminal_keys.is_empty(), "the Terminal has a place too, so its menu has lines to read");
    assert!(!terminal_keys.iter().any(|key| key == LINE), "a Terminal has no Thread to copy: {terminal_keys:?}");
    assert!(!rows(cx, &workspace, terminal).iter().any(|(_, key, _, _)| key == LINE));
}

#[gpui_kit::test]
fn a_press_puts_the_document_of_its_own_thread_on_the_clipboard_and_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _terminal, thread) = a_terminal_and_a_thread(cx);
    hears(cx, &workspace, thread, conversation());
    put(cx, "what I copied");
    choose(cx, handle, &workspace, thread);
    assert_eq!(clipboard(cx).as_deref(), Some("# Thread with Claude\n\n## You\n\nhow do I build it\n\n## Claude\n\nRun `cargo build`.\n"));
    // Markdown is a name, so the note spells it with a capital.
    assert_eq!(note_of(cx, &workspace, thread).as_deref(), Some("Thread copied as Markdown"));
}

#[gpui_kit::test]
fn a_press_puts_nothing_where_the_pane_is_gone_shows_no_thread_or_has_had_nothing_said(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, terminal, thread) = a_terminal_and_a_thread(cx);
    put(cx, "what I copied");
    // A menu that was open when its pane closed, a pane that shows no Thread, and a Thread with nothing said (only the agent's hello, and its thoughts).
    choose(cx, handle, &workspace, 9_999);
    choose(cx, handle, &workspace, terminal);
    hears(cx, &workspace, thread, vec![Event::Reset, hello(), Event::Thought { text: "hm".into() }]);
    choose(cx, handle, &workspace, thread);
    assert_eq!(clipboard(cx).as_deref(), Some("what I copied"), "an empty document never replaces what the person copied");
    assert_eq!(note_of(cx, &workspace, thread), None);
}
