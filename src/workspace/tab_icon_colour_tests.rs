//! When the icon of a tab shows its colour (`tab_icon_colour`, `build117` t3), as the window answers it for the strip, the list of tabs and the
//! overview: one answer for a tab and for a pane (`Workspace::tab_in_colour`), the row of the list that carries it for the pane that speaks for
//! its tab, what a window that says nothing does, and a file that changes while the window is open. What a tile is made of without its colour
//! is `mark::tab_colour_tests`.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::config::TabIconColour;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::{AnyWindowHandle, TestAppContext};

// Numbers that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const A: PaneId = 9301;
const B: PaneId = 9302;
const C: PaneId = 9303;

/// A window of two tabs, the first in front with two panes (the first has the keyboard) and the second behind it with one.
fn open(cx: &mut TestAppContext, rule: TabIconColour) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[A, B], "in front", window, cx);
        tab_of(&mut ws, &[C], "behind", window, cx);
        ws.active = 0;
        ws.config.tab_icon_colour = rule;
        ws
    })
}

fn rule(cx: &mut TestAppContext, workspace: &Entity<Workspace>, rule: TabIconColour) {
    cx.update(|cx| workspace.update(cx, |ws, _| ws.config.tab_icon_colour = rule));
}

/// What the window says of the icon of the pane with the keyboard and of the other pane of the tab at 0, and of the same two of the tab at 1.
fn answers(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> [bool; 4] {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        [ws.tab_in_colour(0, true), ws.tab_in_colour(0, false), ws.tab_in_colour(1, true), ws.tab_in_colour(1, false)]
    })
}

fn colours(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<bool> {
    cx.update(|cx| workspace.read(cx).sidebar_rows(cx)).into_iter().map(|row| row.colour).collect()
}

#[gpui_kit::test]
fn the_window_answers_by_the_rule_for_the_tab_in_front_and_for_the_others(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = open(cx, TabIconColour::Always);
    // The tab in front has its first pane's icon, its second pane's, and then the tab behind has its two answers.
    for (word, expected) in [
        (TabIconColour::Always, [true, true, true, true]),
        (TabIconColour::ActiveTabs, [true, true, false, false]),
        (TabIconColour::ActivePanes, [true, false, false, false]),
        (TabIconColour::Never, [false, false, false, false]),
    ] {
        rule(cx, &workspace, word);
        assert_eq!(answers(cx, &workspace), expected, "{word:?}");
    }
    // The tab behind comes to the front: the answers follow the tab, not the place.
    cx.update(|cx| workspace.update(cx, |ws, _| ws.active = 1));
    rule(cx, &workspace, TabIconColour::ActivePanes);
    assert_eq!(answers(cx, &workspace), [false, false, true, false]);
    rule(cx, &workspace, TabIconColour::ActiveTabs);
    assert_eq!(answers(cx, &workspace), [false, false, true, true]);
}

#[gpui_kit::test]
fn a_window_that_says_nothing_shows_every_colour_as_it_always_did(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = open(cx, TabIconColour::default());
    assert_eq!(answers(cx, &workspace), [true; 4]);
    assert_eq!(colours(cx, &workspace), [true, true], "and so does every row of the list");
}

#[gpui_kit::test]
fn a_row_shows_its_colour_by_the_pane_that_speaks_for_its_tab(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = open(cx, TabIconColour::ActivePanes);
    // No agent: the pane that speaks for the tab is the one that has the keyboard, so the tab in front has its colour and the other has none.
    assert_eq!(colours(cx, &workspace), [true, false]);
    // An agent at work in the second pane speaks for the tab (its dot is the row's), and the keyboard is in the first. Mended to the new fact (`build201_tabs_calm` t1, A667): the
    // list counts the PANES of a tab as the strip does, so a tab of two is a pile whatever they hold, and the card in front of a pile is the pane that the title names, the one with
    // the keyboard, as in the strip. It used to count the programs, a plain terminal was none, and this tab was no pile: its tile was the agent's, which has no keyboard, and was grey.
    let status = PaneStatus {
        state: AgentState::Working,
        message: None,
        serial: 1,
        task: None,
        activity: None,
        agent: Some("claude".to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    };
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&B].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.status = Some(status));
    });
    assert_eq!(cx.update(|cx| workspace.read(cx).sidebar_rows(cx)[0].panes), 2, "the tab holds two panes, so its row is a pile");
    assert_eq!(colours(cx, &workspace), [true, false], "active_panes: the card in front of the pile is the pane that has the keyboard, in colour as it is in the strip");
    rule(cx, &workspace, TabIconColour::ActiveTabs);
    assert_eq!(colours(cx, &workspace), [true, false], "active_tabs: every icon of the tab in front has its colour");
    rule(cx, &workspace, TabIconColour::Always);
    assert_eq!(colours(cx, &workspace), [true, true]);
    rule(cx, &workspace, TabIconColour::Never);
    assert_eq!(colours(cx, &workspace), [false, false]);
}

#[gpui_kit::test]
fn a_file_that_changes_while_the_window_is_open_changes_what_the_rows_show(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = open(cx, TabIconColour::Always);
    let never = Config { tab_icon_colour: TabIconColour::Never, ..Config::default() };
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&never, cx)));
    assert_eq!(colours(cx, &workspace), [false, false]);
    let back = Config::default();
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&back, cx)));
    assert_eq!(colours(cx, &workspace), [true, true], "the key taken out of the file is `always` again");
}
