//! The ways in to a window of an agent's own (`agent_window.rs`): the palette's `Move to window`, and the line of the same words in the menu of an agent's pane (the head's, which a
//! running row of the Sessions list opens) and in the menu of its tab, in the strip and in the list at the side. Each is there for an agent that runs in this window and for nothing
//! else, and each takes the agent out as the command does. The windows are the stand-ins of `agent_window_tests`; nothing is spawned.

use super::agent_window_move_tests::{move_it, seat_of, tab_panes, three_tabs};
use super::menus::{PaneMenuKind, pane_menu_lines};
use super::popover_kit::{click, drawn};
use super::sidebar::{TabDo, tab_menu_items, tab_menu_lines, with_merge_line, with_mute_line, with_window_line};
use super::*;
use crate::palette::{Choice, Command};
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// Whether the palette of this window lists `Move to window`.
fn lists_it(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    cx.update(|cx| workspace.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(Command::MoveToWindow)))
}

/// How many windows the process has open.
fn open_windows(cx: &mut TestAppContext) -> usize {
    cx.update(|cx| cx.windows().len())
}

/// Brings the tab at `ix` to the front.
fn bring_to_front(cx: &mut TestAppContext, workspace: &Entity<Workspace>, ix: usize) {
    cx.update(|cx| workspace.update(cx, |ws, _| ws.active = ix));
}

/// The command `Move to window` asked of a window, as the palette asks it.
fn run_it(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    let _ = handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::MoveToWindow, window, cx)));
    cx.run_until_parked();
}

/// Whether the list that `Move to…` opens for the pane has the line that takes the agent out into a window of its own (MENDED to the new fact: it is a place of the list, `New window`, and no line of the menu).
fn head_menu_has_it(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> bool {
    cx.update(|cx| {
        let facts = workspace.read(cx).pane_facts(id, PaneMenuKind::Head, cx);
        let in_the_menu = pane_menu_lines(PaneMenuKind::Head, facts).keys().concat().contains(&"move-to-window");
        assert!(!in_the_menu, "the menu has the one line `Move to…` and not the window's");
        workspace.read(cx).move_places(id, cx).iter().flatten().any(|line| line.key == "move-to-window")
    })
}

fn at() -> gpui_kit::Point<gpui_kit::Pixels> {
    gpui_kit::point(gpui_kit::px(120.0), gpui_kit::px(160.0))
}

#[gpui_kit::test]
fn the_palette_lists_move_to_window_over_an_agent_that_runs_in_this_window_and_over_nothing_else(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    assert!(lists_it(cx, &first), "the Thread in front is an agent");
    bring_to_front(cx, &first, 0);
    assert!(!lists_it(cx, &first), "a shell is no agent: there is nothing to take out");
    // A terminal that runs an agent is one as the rail counts them, and goes out as a Thread does.
    let terminal = cx.update(|cx| first.read(cx).panes[&3].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.process = Some("claude".to_string())));
    bring_to_front(cx, &first, 2);
    assert!(lists_it(cx, &first), "an agent on its own screen is listed too");
    bring_to_front(cx, &first, 1);
    assert!(move_it(cx, handle, &first, 2));
    let (_, agent) = seat_of(cx, &first, 2);
    // Mended to the new fact (rule 8): the window of an agent was said to have its agent already and to list nothing. It lists the same command, worded as the way back
    // (`Move back to window`), because the window has a way back now (`can_move_back_to_window`).
    assert!(lists_it(cx, &agent), "the window of an agent lists the command: for it the command is the way back");
    assert_eq!(Command::MoveToWindow.title_while_on(), Some("Move back to window"), "worded as the way back");
    assert!(lists_it(cx, &first), "the agent that stayed is in front of the first window now, and it can go out too");
}

#[gpui_kit::test]
fn the_command_takes_out_the_agent_in_front_and_over_a_shell_it_leaves_everything_as_it_is(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    let before = open_windows(cx);
    bring_to_front(cx, &first, 0);
    run_it(cx, handle, &first);
    assert_eq!(open_windows(cx), before, "a shell stays where it is: no window was made for it");
    assert_eq!(tab_panes(cx, &first), vec![vec![1], vec![2], vec![3]], "and no tab was taken away");
    bring_to_front(cx, &first, 1);
    run_it(cx, handle, &first);
    assert_eq!(open_windows(cx), before + 1, "the Thread in front went into a window of its own");
    assert_eq!(tab_panes(cx, &first), vec![vec![1], vec![3]]);
    let (agent_handle, agent) = seat_of(cx, &first, 2);
    // Mended to the new fact (rule 8): asked again in the window that has the agent, the command made no second window and left the agent where it was. It is the way back now
    // (`move_back_to_window`): still no second window, and the agent goes home as a tab of the window it came from, at its place, and the window of the agent closes.
    run_it(cx, agent_handle, &agent);
    assert_eq!(open_windows(cx), before, "asked again in the window that has the agent, the command makes no second window: it closes this one");
    assert_eq!(tab_panes(cx, &first), vec![vec![1], vec![2], vec![3]], "and the agent is back among the tabs, at the place its tab stood");
}

#[gpui_kit::test]
fn the_head_menu_of_an_agent_has_the_line_and_a_press_on_it_takes_the_agent_out(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    assert!(head_menu_has_it(cx, &first, 2), "the head's menu of a Thread has the line");
    assert!(!head_menu_has_it(cx, &first, 1), "and the head's menu of a shell has not");
    // MENDED to the new fact: the places that a pane can go to are one list that both menus open, so the menu that a right press on the screen opens has the way out as the head's has.
    let on_the_screen = cx.update(|cx| first.read(cx).pane_facts(2, PaneMenuKind::Screen, cx).window.is_some());
    assert!(on_the_screen, "the list of places is the same behind both menus");
    cx.update_window(handle, |_, window, cx| first.update(cx, |ws, cx| ws.open_head_menu(2, at(), window, cx))).expect("the window is open");
    cx.run_until_parked();
    click(cx, handle, "pane-menu-", "pane-menu-move");
    cx.run_until_parked();
    assert!(drawn(cx, handle, "pane-menu-").iter().any(|name| name == "pane-menu-move-to-window"), "the line is drawn in the list");
    click(cx, handle, "pane-menu-", "pane-menu-move-to-window");
    cx.run_until_parked();
    assert_eq!(tab_panes(cx, &first), vec![vec![1], vec![3]], "the press took the Thread out of this window");
    let (_, agent) = seat_of(cx, &first, 2);
    assert_eq!(tab_panes(cx, &agent), vec![vec![2]], "and into a window of its own");
    assert!(!head_menu_has_it(cx, &agent, 2), "where its head's menu has no second window to offer");
}

#[test]
fn the_line_of_a_tabs_menu_stands_after_the_lines_that_say_where_the_tab_stands_and_is_there_only_when_asked_for() {
    let base = || with_mute_line(tab_menu_items(false, false, false, true), false);
    let lines = || tab_menu_lines(base(), true, true, true);
    fn keys(lines: &[(&'static str, &'static str, TabDo, bool)]) -> Vec<&'static str> {
        lines.iter().map(|line| line.1).collect()
    }
    assert_eq!(keys(&with_window_line(lines(), false)), keys(&lines()), "a tab with no agent to take out has no line");
    let plain = keys(&with_window_line(lines(), true));
    let at = plain.iter().position(|key| *key == "move-to-window").expect("the line is there for an agent");
    assert_eq!(plain[at - 1], "move-down", "it follows the two lines that move the tab");
    assert!(plain.iter().position(|key| *key == "close").is_some_and(|close| close > at), "and stands before the lines that close it");
    let merged = keys(&with_window_line(with_merge_line(lines(), true), true));
    let at = merged.iter().position(|key| *key == "move-to-window").expect("the line is there for an agent");
    assert_eq!(merged[at - 1], "into-front", "and follows the line that puts the tab into the one in front, where there is one");
}

#[gpui_kit::test]
fn the_menu_of_an_agents_tab_has_the_line_that_takes_it_out_and_the_menu_of_a_shells_tab_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    let (shell, thread) = cx.update(|cx| (first.read(cx).tabs[0].id, first.read(cx).tabs[1].id));
    cx.update_window(handle, |_, window, cx| first.update(cx, |ws, cx| ws.open_tab_menu(shell, at(), window, cx))).expect("the window is open");
    cx.run_until_parked();
    let lines = drawn(cx, handle, "tab-menu-");
    assert!(lines.iter().any(|name| name == "tab-menu-rename") && !lines.iter().any(|name| name == "tab-menu-move-to-window"), "a shell's tab has the menu and not the line: {lines:?}");
    cx.update_window(handle, |_, window, cx| first.update(cx, |ws, cx| ws.open_tab_menu(thread, at(), window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(drawn(cx, handle, "tab-menu-").iter().any(|name| name == "tab-menu-move-to-window"), "the tab of a Thread has it");
    click(cx, handle, "tab-menu-", "tab-menu-move-to-window");
    cx.run_until_parked();
    assert_eq!(tab_panes(cx, &first), vec![vec![1], vec![3]], "the press took the Thread of the tab out of this window");
    let (_, agent) = seat_of(cx, &first, 2);
    assert_eq!(tab_panes(cx, &agent), vec![vec![2]]);
}

#[test]
fn the_command_has_no_key_of_its_own_and_the_keyboard_page_lists_it_for_a_person_to_give_one() {
    assert_eq!(Command::MoveToWindow.shortcut(), None, "no chord is taken for it");
    assert_eq!(Command::MoveToWindow.key_id(), None, "and no row of the table of keys is written for it");
    assert_eq!(crate::keymap::commands::id_of(Command::MoveToWindow), Some("move-to-window"), "the Keyboard page has the row that is made for it, with no key until one is given");
    assert_eq!(Command::ALL.iter().filter(|command| **command == Command::MoveToWindow).count(), 1, "the palette lists it once");
}
