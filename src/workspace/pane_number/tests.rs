//! `Copy pane number` (`build105`, t5): the palette's command and the line of the pane's menu put the number that `cursio ps` prints for the pane on
//! the clipboard, whichever pane it is; for a pane that is gone they put nothing; the line is in the head menu of every pane (a Terminal's and a
//! Thread's) and in no other menu; and a window with no pane does not list the command. The window is GPUI's test platform with stand-in panes.

use super::*;
use crate::wire::pane_info_for_test;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::menus::{PaneMenuKind, pane_menu_lines};
use crate::workspace::pane_view::HeaderMenuDo;
use crate::workspace::popover_kit::window;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, ClipboardItem, TestAppContext};

/// A window with one tab of three panes, side by side: the keyboard is in the first, 41.
fn three_panes(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[41, 42, 43], "numbers", window, cx);
        ws
    })
}

/// What the clipboard holds as text.
fn clipboard(cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
}

/// Something the person copied a moment ago.
fn put(cx: &mut TestAppContext, text: &str) {
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string(text.to_string())));
}

/// A command of the palette, run in the window.
fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, command: Command) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(command, window, cx))).expect("the window is open");
}

/// A line of the head menu of a pane, chosen.
fn choose(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId, what: HeaderMenuDo) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.header_menu_do(what, pane, window, cx))).expect("the window is open");
}

/// The first word of the row that `cursio ps` prints for a pane that has this number: what a person would copy from the table.
fn what_ps_prints(id: PaneId) -> String {
    let text = crate::control::table(&[pane_info_for_test(id)], None);
    text.lines().nth(1).and_then(|row| row.split_whitespace().next()).unwrap_or_default().to_string()
}

/// The keys of the lines of the menu `kind` of this pane, in the order they are shown.
fn keys_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, kind: PaneMenuKind) -> Vec<String> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        pane_menu_lines(kind, ws.pane_facts(pane, kind, cx)).groups.into_iter().flatten().map(|line| line.key).collect()
    })
}

/// What the foot line of a pane says.
fn note_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Option<String> {
    cx.update(|cx| workspace.read(cx).panes[&pane].note.as_ref().map(|note| note.text.clone()))
}

#[gpui_kit::test]
fn the_palette_command_puts_the_number_of_the_pane_with_the_keyboard_on_the_clipboard(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = three_panes(cx);
    put(cx, "what I copied");
    run(cx, handle, &workspace, Command::CopyPaneNumber);
    assert_eq!(clipboard(cx).as_deref(), Some("41"));
    assert_eq!(clipboard(cx), Some(what_ps_prints(41)), "the number that `cursio ps` prints for it");
    // The keyboard moves to another pane of the tab: its number is what the command takes.
    cx.update(|cx| workspace.update(cx, |ws, _| ws.tabs[ws.active].focused = 43));
    run(cx, handle, &workspace, Command::CopyPaneNumber);
    assert_eq!(clipboard(cx), Some(what_ps_prints(43)));
    // And it says so, on the pane that has it.
    assert_eq!(note_of(cx, &workspace, 43).as_deref(), Some("Pane number 43 copied"));
    assert_eq!(note_of(cx, &workspace, 42), None, "nothing is said on a pane that was not copied");
}

#[gpui_kit::test]
fn the_line_of_the_pane_menu_puts_the_number_of_its_own_pane_on_the_clipboard_and_not_the_one_with_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = three_panes(cx);
    put(cx, "what I copied");
    choose(cx, handle, &workspace, 42, HeaderMenuDo::CopyPaneNumber);
    assert_eq!(clipboard(cx), Some(what_ps_prints(42)));
    assert_eq!(note_of(cx, &workspace, 42).as_deref(), Some("Pane number 42 copied"));
    assert_eq!(note_of(cx, &workspace, 41), None);
}

#[gpui_kit::test]
fn a_pane_that_is_gone_puts_nothing_on_the_clipboard(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = three_panes(cx);
    put(cx, "what I copied");
    // A menu that was open when its pane closed, and a tab with no pane that the keyboard is in.
    choose(cx, handle, &workspace, 999, HeaderMenuDo::CopyPaneNumber);
    assert_eq!(clipboard(cx).as_deref(), Some("what I copied"));
    cx.update(|cx| workspace.update(cx, |ws, _| ws.tabs[ws.active].focused = 998));
    run(cx, handle, &workspace, Command::CopyPaneNumber);
    assert_eq!(clipboard(cx).as_deref(), Some("what I copied"));
}

#[gpui_kit::test]
fn a_window_with_no_tab_does_not_list_the_command_and_copies_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    put(cx, "what I copied");
    let listed = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(Command::CopyPaneNumber)));
    assert!(!listed(cx), "a window with no pane has no number to copy");
    run(cx, handle, &workspace, Command::CopyPaneNumber);
    assert_eq!(clipboard(cx).as_deref(), Some("what I copied"));
}

#[gpui_kit::test]
fn the_palette_lists_the_command_where_a_pane_has_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = three_panes(cx);
    let entry = cx.update(|cx| workspace.read(cx).palette_entries(cx).into_iter().find(|entry| entry.choice == Choice::Command(Command::CopyPaneNumber)));
    let entry = entry.expect("the palette lists Copy pane number");
    assert_eq!(entry.title, "Copy pane number");
    // The command has no key of its own: a number is copied from a menu or the palette, never by a chord that a program in the pane might want.
    assert_eq!(Command::CopyPaneNumber.shortcut(), None);
}

#[gpui_kit::test]
fn every_pane_has_the_line_in_its_head_menu_and_the_other_menu_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = three_panes(cx);
    // The second pane is a Thread of an agent that has a session: its head menu has the line for the session as well.
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&42].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[crate::chat::Event::Reset, crate::chat::Event::Hello { who: "Claude".into(), cwd: "/w/42".into(), ready: true, session: Some("number-42".into()) }],
                cx,
            );
        });
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    for pane in [41, 42, 43] {
        let head = keys_of(cx, &workspace, pane, PaneMenuKind::Head);
        assert_eq!(head.iter().filter(|key| key.as_str() == "copy-pane-number").count(), 1, "pane {pane}: {head:?}");
        let screen = keys_of(cx, &workspace, pane, PaneMenuKind::Screen);
        assert!(!screen.iter().any(|key| key == "copy-pane-number"), "pane {pane}: {screen:?}");
    }
    let thread = keys_of(cx, &workspace, 42, PaneMenuKind::Head);
    assert!(thread.iter().any(|key| key == "copy-session-id"), "the Thread keeps its own line: {thread:?}");
}

/// What the line `Copy session ID` of the head menu of a pane would copy, or none where the menu has no such line.
fn session_line(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Option<HeaderMenuDo> {
    cx.update(|cx| workspace.read(cx).header_menu_rows(pane, cx).into_iter().find(|(_, key, _, _)| key == "copy-session-id").map(|(_, _, what, _)| what))
}

/// A pane in the agent's own screen gives its session number as a Thread does (fix216, A596: the Thread could, the screen could not). The session is the one
/// the agent said by its hooks, or else the one the pane was started to go back to (`omp --resume ID`); a pane with no session known has no line, and the
/// palette's command is listed and copies for the panes that have one.
#[gpui_kit::test]
fn a_pane_in_the_agents_own_screen_gives_its_session_id_and_one_with_none_known_has_no_line(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = three_panes(cx);
    cx.update(|cx| {
        // Pane 41 was started to go back to a session, as a row of the Sessions panel does; pane 42's agent said which session it is in; pane 43 has none.
        let (back_to_session, said_session) = {
            let ws = workspace.read(cx);
            (ws.panes[&41].terminal.clone(), ws.panes[&42].terminal.clone())
        };
        back_to_session.update(cx, |terminal, _| terminal.resumes("screen-41".to_string()));
        said_session.update(cx, |terminal, _| terminal.agent_says_session("screen-42"));
        assert!(workspace.read(cx).panes.values().all(|pane| !pane.shows_chat()), "all three are the agent's own screen or a shell, none shows a Thread");
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");

    assert_eq!(session_line(cx, &workspace, 41), Some(HeaderMenuDo::CopySessionId("screen-41".to_string())), "the pane that was started to go back to a session");
    assert_eq!(session_line(cx, &workspace, 42), Some(HeaderMenuDo::CopySessionId("screen-42".to_string())), "the pane whose agent said its session");
    assert_eq!(session_line(cx, &workspace, 43), None, "no session known, no line");

    // The line copies that session and says so on the pane; a line of a pane with none puts nothing on the clipboard.
    put(cx, "what I copied");
    let what = session_line(cx, &workspace, 42).expect("the line");
    choose(cx, handle, &workspace, 42, what);
    assert_eq!(clipboard(cx).as_deref(), Some("screen-42"));
    assert_eq!(note_of(cx, &workspace, 42).as_deref(), Some("Session ID copied"));

    // The palette's command is for the pane that has the keyboard: listed and doing it where it has a session, not listed and doing nothing where it has none.
    let listed = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(Command::CopySessionId)));
    put(cx, "what I copied");
    assert!(listed(cx), "pane 41 has the keyboard and a session");
    run(cx, handle, &workspace, Command::CopySessionId);
    assert_eq!(clipboard(cx).as_deref(), Some("screen-41"));
    put(cx, "what I copied");
    cx.update(|cx| workspace.update(cx, |ws, _| ws.tabs[ws.active].focused = 43));
    assert!(!listed(cx), "pane 43 has none to copy");
    run(cx, handle, &workspace, Command::CopySessionId);
    assert_eq!(clipboard(cx).as_deref(), Some("what I copied"));
}

#[gpui_kit::test]
fn a_big_pane_number_is_copied_whole(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[123_456_789], "big", window, cx);
        ws
    });
    run(cx, handle, &workspace, Command::CopyPaneNumber);
    assert_eq!(clipboard(cx).as_deref(), Some("123456789"));
    assert_eq!(clipboard(cx), Some(what_ps_prints(123_456_789)));
}
