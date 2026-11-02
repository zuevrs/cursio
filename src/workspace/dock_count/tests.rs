//! Which tabs the Dock badge may add to the asks (`build105`, t3): each tab that holds an agent that finished or failed while nobody looked, once,
//! until somebody looks; never an agent that asks (the queue counts it) nor one that is at work, never a tab that is being looked at, and a
//! tab that is only selected in a window that is away is not being looked at.

use super::*;
use crate::config::{Config, DockCounts};
use crate::wire::{AgentState, PaneStatus};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::float_window_tests::run;
use crate::workspace::popover_kit::window;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// How an agent that said its state stands.
fn stands(state: AgentState) -> PaneStatus {
    PaneStatus {
        state,
        message: None,
        serial: 1,
        task: None,
        activity: None,
        agent: Some("claude".to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    }
}

/// Three tabs: one pane (61) at the front, one tab of two panes (62 and 63), and one of a pane (64).
fn three_tabs(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let made = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[61], "front", window, cx);
        tab_of(&mut ws, &[62, 63], "two panes", window, cx);
        tab_of(&mut ws, &[64], "last", window, cx);
        ws.active = 0;
        ws.in_front = true;
        ws
    });
    crate::notify::pretend_active(Some(true));
    made
}

/// What an agent in the pane says of how it stands (none: it says nothing, as a program that is no agent), and whether the window marked the
/// pane as one that nobody has looked at, which is what `attend` does when something happens that nobody watches.
fn says(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, state: Option<AgentState>, unseen: bool) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.status = state.map(stands));
    });
    workspace.update(cx, |ws, _| ws.panes.get_mut(&pane).expect("the pane is there").attention = unseen);
}

/// How many tabs the badge would add, the window being in front or away. Mended to the NEW fact (fix163, t2): the tabs are counted by the one
/// rule (`config::grid::dock_number`, `Workspace::dock_standing`) and `unseen_done_tabs` is gone; this reads the number with no ask in the queue
/// and the choice `waiting_and_done`, which is what build105 asked of the old function, so every assertion below is as it was.
fn counted(cx: &mut TestAppContext, workspace: &Entity<Workspace>, window_active: bool) -> usize {
    let config = Config { dock_badge_counts: Some(DockCounts::WaitingAndDone), ..Config::default() };
    cx.update(|cx| crate::config::grid::dock_number(&workspace.read(cx).dock_standing(window_active, cx), &config.notifications, config.dock()))
}

#[gpui_kit::test]
fn a_tab_that_holds_an_agent_that_finished_or_failed_unseen_counts_once_however_many_of_its_panes_did(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = three_tabs(cx);
    assert_eq!(counted(cx, &workspace, false), 0, "nothing has happened");

    says(cx, &workspace, 62, Some(AgentState::Done), true);
    assert_eq!(counted(cx, &workspace, false), 1, "an agent finished and nobody looked");
    says(cx, &workspace, 63, Some(AgentState::Error), true);
    assert_eq!(counted(cx, &workspace, false), 1, "the same tab: two of its panes ended, and the tab is one");
    says(cx, &workspace, 64, Some(AgentState::Error), true);
    assert_eq!(counted(cx, &workspace, false), 2, "an agent that failed counts too, in its own tab");
}

#[gpui_kit::test]
fn an_agent_that_asks_or_works_and_a_program_that_is_no_agent_do_not_count_here(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = three_tabs(cx);
    // Waiting is the queue's: counted there once, and never here as well.
    says(cx, &workspace, 62, Some(AgentState::Waiting), true);
    // At work: nothing is wanted now.
    says(cx, &workspace, 64, Some(AgentState::Working), true);
    assert_eq!(counted(cx, &workspace, false), 0);
    // A program that rang a bell has no word of how it stands: its mark is the window's own, and no agent ended.
    says(cx, &workspace, 63, None, true);
    assert_eq!(counted(cx, &workspace, false), 0);
    // An agent that finished but whose pane nobody left unseen is a tab that was looked at.
    says(cx, &workspace, 64, Some(AgentState::Done), false);
    assert_eq!(counted(cx, &workspace, false), 0, "the mark says it was seen");
}

#[gpui_kit::test]
fn the_agent_going_back_to_work_takes_its_tab_out_of_the_count(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = three_tabs(cx);
    says(cx, &workspace, 64, Some(AgentState::Done), true);
    assert_eq!(counted(cx, &workspace, false), 1);
    // `status_changed` clears the mark when the agent goes on to the next thing.
    says(cx, &workspace, 64, Some(AgentState::Working), false);
    assert_eq!(counted(cx, &workspace, false), 0);
}

#[gpui_kit::test]
fn a_tab_in_front_of_a_window_in_front_never_counts_and_one_that_is_only_selected_in_a_window_that_is_away_does(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = three_tabs(cx);
    // The tab at the front is the one being looked at. Whatever its mark says, it is not counted while the window is in front.
    says(cx, &workspace, 61, Some(AgentState::Done), true);
    assert_eq!(counted(cx, &workspace, true), 0, "the person is looking at it");
    // The window goes away with that tab selected: nobody looks at it now, and the agent finished before anyone saw it.
    assert_eq!(counted(cx, &workspace, false), 1);
    // A tab behind the front one counts even while the window is in front.
    says(cx, &workspace, 64, Some(AgentState::Error), true);
    assert_eq!(counted(cx, &workspace, true), 1);
    assert_eq!(counted(cx, &workspace, false), 2);
    // A workspace that is not the machine in front of the window has no tab that is looked at.
    workspace.update(cx, |ws, _| ws.in_front = false);
    assert_eq!(counted(cx, &workspace, true), 2);
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn looking_at_the_tab_ends_its_count_for_good(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = three_tabs(cx);
    says(cx, &workspace, 64, Some(AgentState::Done), true);
    assert_eq!(counted(cx, &workspace, false), 1);
    // The person goes to the tab, and the window, in front, notices where the keyboard is (`sync_focus`, which a frame does): the mark goes.
    workspace.update(cx, |ws, _| ws.active = 2);
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.sync_focus(window, cx))).expect("the window is open");
    assert!(!cx.update(|cx| workspace.read(cx).panes[&64].attention), "the pane was looked at");
    // And the person goes back to the first tab: the agent has not ended again, and the tab is not counted.
    workspace.update(cx, |ws, _| ws.active = 0);
    assert_eq!(counted(cx, &workspace, false), 0);
    assert_eq!(counted(cx, &workspace, true), 0);
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn a_window_with_no_tab_and_a_pane_that_went_count_nothing_and_do_not_panic(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = three_tabs(cx);
    says(cx, &workspace, 64, Some(AgentState::Done), true);
    // `active` may point past the tabs for a moment while one closes: nothing is looked at then, and nothing breaks.
    workspace.update(cx, |ws, _| ws.active = 99);
    assert_eq!(counted(cx, &workspace, true), 1);
    // A pane that is in a tab's tree and not in the window's table (it went) is no pane that ended.
    workspace.update(cx, |ws, _| {
        ws.panes.remove(&64);
    });
    assert_eq!(counted(cx, &workspace, false), 0);
    workspace.update(cx, |ws, _| ws.tabs.clear());
    assert_eq!(counted(cx, &workspace, false), 0);
    crate::notify::pretend_active(None);
}

// ---- fix163, t2: where a pane can stand besides its split, and a state that is not only Done ------------------------------------------------

/// How many the badge would add with the settings file as `text` says it: the one rule over what the window holds.
fn counted_by(cx: &mut TestAppContext, workspace: &Entity<Workspace>, window_active: bool, text: &str) -> usize {
    let config = Config::parse(text).expect("the file is read");
    cx.update(|cx| crate::config::grid::dock_number(&workspace.read(cx).dock_standing(window_active, cx), &config.notifications, config.dock()))
}

/// Pops the pane `id` out of its tab's split into a float over it.
fn floated(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, id: PaneId) {
    assert!(run(cx, handle, workspace, |ws, window, cx| ws.pop_out(id, window, cx)), "pane {id} floated");
}

#[gpui_kit::test]
fn a_float_is_a_pane_of_its_tab_and_what_ended_in_it_counts_with_the_tab_once(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = three_tabs(cx);
    floated(cx, handle, &workspace, 63);
    // A NEW fact (fix163, t2): build105 read the panes of the split only, so an agent that ended in a float was never counted. A float is one
    // of its tab's panes, as every other place that asks a tab which panes are its own already says.
    says(cx, &workspace, 63, Some(AgentState::Done), true);
    assert_eq!(counted(cx, &workspace, false), 1, "the agent in the float ended while nobody looked");
    says(cx, &workspace, 62, Some(AgentState::Error), true);
    assert_eq!(counted(cx, &workspace, false), 1, "the pane under it ended too: one tab, one count");
    // The tab in front of a window in front is looked at, its floats with it.
    workspace.update(cx, |ws, _| ws.active = 1);
    assert_eq!(counted(cx, &workspace, true), 0, "the person is looking at the tab and its float");
    assert_eq!(counted(cx, &workspace, false), 1, "and when the window is away nobody is");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn a_pane_in_the_pile_is_a_unit_of_its_own_and_counts_until_it_is_dealt_back_and_looked_at(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = three_tabs(cx);
    says(cx, &workspace, 64, Some(AgentState::Done), true);
    assert_eq!(counted(cx, &workspace, false), 1, "its tab holds it");
    // The pane is the only one of its tab, so its tab goes to the pile with it: the pane is counted for itself, as a unit that no tab holds.
    assert!(run(cx, handle, &workspace, |ws, window, cx| ws.park_pane(64, window, cx)), "the pane went to the pile");
    assert_eq!(cx.update(|cx| workspace.read(cx).tabs.len()), 2, "its tab went with it");
    assert_eq!(counted(cx, &workspace, false), 1, "the agent that ended is in the pile, and nobody has seen it end");
    assert_eq!(counted(cx, &workspace, true), 1, "the pile is no tab that is looked at");
    // A second pane in the pile is a second unit, not the same tab.
    says(cx, &workspace, 61, Some(AgentState::Error), true);
    assert!(run(cx, handle, &workspace, |ws, window, cx| ws.park_pane(61, window, cx)), "the pane at the front went to the pile too");
    assert_eq!(counted(cx, &workspace, false), 2, "two cards, two units");
    // Dealt back into the tab in front, the pane is one of that tab's panes and looked at with it.
    assert!(run(cx, handle, &workspace, |ws, window, cx| ws.deal_back(64, window, cx)), "the card was dealt back");
    assert_eq!(counted(cx, &workspace, true), 1, "the one that is still in the pile");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn a_tab_at_work_is_counted_only_while_the_grid_says_the_badge_of_working_is_on(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = three_tabs(cx);
    says(cx, &workspace, 64, Some(AgentState::Working), false);
    says(cx, &workspace, 62, Some(AgentState::Working), false);
    says(cx, &workspace, 63, Some(AgentState::Working), false);
    assert_eq!(counted_by(cx, &workspace, false, ""), 0, "the badge of Working is off unless the file ticks it");
    assert_eq!(counted_by(cx, &workspace, false, "[notifications]\nworking_badge = true\n"), 2, "two tabs are at work, one of them with two panes");
    assert_eq!(counted_by(cx, &workspace, false, "dock_badge = false\n[notifications]\nworking_badge = true\n"), 0, "the master of the column wins");
    // The tab that is being looked at is never counted, whatever the cell says.
    assert_eq!(counted_by(cx, &workspace, true, "[notifications]\nworking_badge = true\n"), 2, "the tab in front is not one of the two: it holds nobody at work");
    says(cx, &workspace, 61, Some(AgentState::Working), false);
    assert_eq!(counted_by(cx, &workspace, true, "[notifications]\nworking_badge = true\n"), 2, "the one in front is looked at, and still not counted");
    assert_eq!(counted_by(cx, &workspace, false, "[notifications]\nworking_badge = true\n"), 3, "with the window away it is");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn the_same_tab_is_one_whatever_it_holds_and_the_choice_is_only_the_default_of_the_cells(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = three_tabs(cx);
    says(cx, &workspace, 62, Some(AgentState::Done), true);
    says(cx, &workspace, 63, Some(AgentState::Working), false);
    // Not said: the choice makes the Error and Done cells, and Working stays off.
    assert_eq!(counted_by(cx, &workspace, false, "dock_badge_counts = \"waiting\"\n"), 0);
    assert_eq!(counted_by(cx, &workspace, false, "dock_badge_counts = \"waiting_and_done\"\n"), 1);
    // Said: the cell wins whichever way the choice is.
    assert_eq!(counted_by(cx, &workspace, false, "dock_badge_counts = \"waiting\"\n[notifications]\ndone_badge = true\n"), 1, "a cell that is ticked");
    assert_eq!(counted_by(cx, &workspace, false, "dock_badge_counts = \"waiting_and_done\"\n[notifications]\ndone_badge = false\n"), 0, "a cell that is not");
    // The tab holds a state of two cells that are on: it is counted once.
    assert_eq!(counted_by(cx, &workspace, false, "dock_badge_counts = \"waiting_and_done\"\n[notifications]\nworking_badge = true\n"), 1, "one tab, two states, one count");
    crate::notify::pretend_active(None);
}
