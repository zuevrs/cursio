//! The tab of a helper that has finished, closed by the window when `[orchestration] helpers_close` says so (`helper_close.rs`): with the setting at `never` nothing is closed however long
//! a finished helper stands; with a time, the tab closes when the helper has been finished, read, quiet and out of front for that long and not before, and a helper that is not
//! calm (unread, at work, in front, kept with the pin, beside another pane, or no helper at all) keeps its tab, its time beginning again when it is calm. A window of GPUI's test
//! platform with stand-in panes whose agents are set as the server tells them; the clock is stepped by hand and the look that the timer makes is called as the timer does.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::config::HelpersClose;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

// Numbers that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const MANAGER: PaneId = 9301;
const HELPER: PaneId = 9302;
const OTHER: PaneId = 9303;

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, crate::widgets::TestStepClockGuard);

fn agent(state: AgentState) -> PaneStatus {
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

/// A window with the Manager in tab 0 (in front), then a tab for each of `helpers` (the panes of a tab are all started by the Manager) and one for each of `plain` (agents that no
/// Manager started); the setting as asked.
fn open(cx: &mut TestAppContext, close: HelpersClose, helpers: &[&[PaneId]], plain: &[PaneId]) -> Opened {
    let clock = crate::widgets::step_clock_in_test();
    let helpers: Vec<Vec<PaneId>> = helpers.iter().map(|tab| tab.to_vec()).collect();
    let plain = plain.to_vec();
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[MANAGER], "manager", window, cx);
        for panes in &helpers {
            tab_of(&mut ws, panes, &format!("helper {}", panes[0]), window, cx);
            for id in panes {
                ws.session.note_parent_pane(*id, MANAGER);
            }
        }
        for id in &plain {
            tab_of(&mut ws, &[*id], &format!("agent {id}"), window, cx);
        }
        ws.active = 0;
        ws.config.orchestration.helpers_close = close;
        ws
    });
    (guard, handle, view, clock)
}

/// What the server says of a pane: an agent in it that is at this.
fn says(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, state: AgentState) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.status = Some(agent(state)));
    });
}

/// Whether what the helper ended with was looked at (the bell that rang while nobody looked is the flag, `Pane::attention`).
fn unread(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, unseen: bool) {
    cx.update(|cx| workspace.update(cx, |ws, _| ws.panes.get_mut(&pane).expect("the pane").attention = unseen));
}

/// The look that the timer makes, once.
fn look(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_calm_helpers(window, cx))).expect("the window is open");
}

/// The panes that the window holds, in order.
fn panes(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<PaneId> {
    cx.update(|cx| {
        let mut ids: Vec<PaneId> = workspace.read(cx).panes.keys().copied().collect();
        ids.sort_unstable();
        ids
    })
}

fn tabs(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> usize {
    cx.update(|cx| workspace.read(cx).tabs.len())
}

/// A look now, the clock moved on by `secs`, and a look again: the two that a window makes a second or more apart.
fn after(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, secs: u64) {
    look(cx, handle, workspace);
    crate::widgets::advance_clock(Duration::from_secs(secs));
    look(cx, handle, workspace);
}

#[gpui_kit::test]
fn with_never_nothing_is_closed_however_long_a_finished_helper_that_was_read_stands(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _clock) = open(cx, HelpersClose::Never, &[&[HELPER]], &[]);
    says(cx, &workspace, HELPER, AgentState::Done);
    unread(cx, &workspace, HELPER, false);
    after(cx, handle, &workspace, 3 * 60 * 60);
    assert_eq!(panes(cx, &workspace), [MANAGER, HELPER], "the tab stays where the person did not ask");
    assert_eq!(tabs(cx, &workspace), 2);
}

#[gpui_kit::test]
fn a_finished_helper_that_was_read_loses_its_tab_when_the_time_is_over_and_not_before(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _clock) = open(cx, HelpersClose::After5, &[&[HELPER]], &[]);
    says(cx, &workspace, HELPER, AgentState::Done);
    unread(cx, &workspace, HELPER, false);
    // The first look is where the time begins; a second short of five minutes is not five minutes.
    after(cx, handle, &workspace, 299);
    assert_eq!(panes(cx, &workspace), [MANAGER, HELPER], "299 seconds");
    crate::widgets::advance_clock(Duration::from_secs(1));
    look(cx, handle, &workspace);
    assert_eq!(panes(cx, &workspace), [MANAGER], "five minutes: the helper's tab is gone, and the Manager's is not");
    assert_eq!(tabs(cx, &workspace), 1);
    assert_eq!(cx.update(|cx| workspace.read(cx).active), 0, "the tab in front is still the Manager's");
}

#[gpui_kit::test]
fn each_word_of_the_setting_waits_as_long_as_it_says(cx: &mut TestAppContext) {
    for (close, secs) in [(HelpersClose::After5, 5 * 60), (HelpersClose::After30, 30 * 60), (HelpersClose::After60, 60 * 60)] {
        let (_guard, handle, workspace, _clock) = open(cx, close, &[&[HELPER]], &[]);
        says(cx, &workspace, HELPER, AgentState::Done);
        unread(cx, &workspace, HELPER, false);
        after(cx, handle, &workspace, secs - 1);
        assert_eq!(panes(cx, &workspace), [MANAGER, HELPER], "{close:?}: a second short");
        crate::widgets::advance_clock(Duration::from_secs(1));
        look(cx, handle, &workspace);
        assert_eq!(panes(cx, &workspace), [MANAGER], "{close:?}: as long as it says");
    }
}

#[gpui_kit::test]
fn a_helper_that_finished_while_nobody_looked_keeps_its_tab_until_it_is_read_and_then_waits_its_time(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _clock) = open(cx, HelpersClose::After5, &[&[HELPER]], &[]);
    says(cx, &workspace, HELPER, AgentState::Done);
    unread(cx, &workspace, HELPER, true);
    after(cx, handle, &workspace, 2 * 60 * 60);
    assert_eq!(panes(cx, &workspace), [MANAGER, HELPER], "what it said is unread: two hours do not close it");
    // Looked at: the time begins now, not two hours ago.
    unread(cx, &workspace, HELPER, false);
    look(cx, handle, &workspace);
    assert_eq!(panes(cx, &workspace), [MANAGER, HELPER], "the look that sees it read only begins the time");
    after(cx, handle, &workspace, 5 * 60);
    assert_eq!(panes(cx, &workspace), [MANAGER], "five minutes after it was read");
}

#[gpui_kit::test]
fn a_kept_tab_is_never_closed_and_one_that_is_let_go_waits_its_time_from_then(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _clock) = open(cx, HelpersClose::After5, &[&[HELPER]], &[]);
    says(cx, &workspace, HELPER, AgentState::Done);
    unread(cx, &workspace, HELPER, false);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.tabs[1].pinned = true));
    after(cx, handle, &workspace, 3 * 60 * 60);
    assert_eq!(panes(cx, &workspace), [MANAGER, HELPER], "the pin is the word that it stays");
    cx.update(|cx| workspace.update(cx, |ws, _| ws.tabs[1].pinned = false));
    look(cx, handle, &workspace);
    assert_eq!(panes(cx, &workspace), [MANAGER, HELPER], "taking the pin off begins the time, it does not end it");
    after(cx, handle, &workspace, 5 * 60);
    assert_eq!(panes(cx, &workspace), [MANAGER]);
}

#[gpui_kit::test]
fn the_tab_in_front_stays_while_it_is_in_front_and_its_time_begins_when_the_person_leaves_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _clock) = open(cx, HelpersClose::After5, &[&[HELPER]], &[]);
    says(cx, &workspace, HELPER, AgentState::Done);
    unread(cx, &workspace, HELPER, false);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.active = 1));
    after(cx, handle, &workspace, 60 * 60);
    assert_eq!(panes(cx, &workspace), [MANAGER, HELPER], "someone may be reading it");
    cx.update(|cx| workspace.update(cx, |ws, _| ws.active = 0));
    look(cx, handle, &workspace);
    assert_eq!(panes(cx, &workspace), [MANAGER, HELPER], "left now: the time begins now");
    after(cx, handle, &workspace, 5 * 60);
    assert_eq!(panes(cx, &workspace), [MANAGER]);
}

#[gpui_kit::test]
fn a_helper_that_goes_to_work_again_begins_its_time_anew_and_one_that_asks_or_failed_is_never_closed(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _clock) = open(cx, HelpersClose::After5, &[&[HELPER]], &[]);
    unread(cx, &workspace, HELPER, false);
    says(cx, &workspace, HELPER, AgentState::Done);
    after(cx, handle, &workspace, 4 * 60);
    // It is given another message and works: the four minutes do not count.
    says(cx, &workspace, HELPER, AgentState::Working);
    after(cx, handle, &workspace, 60);
    assert_eq!(panes(cx, &workspace), [MANAGER, HELPER], "at work");
    says(cx, &workspace, HELPER, AgentState::Done);
    after(cx, handle, &workspace, 4 * 60);
    assert_eq!(panes(cx, &workspace), [MANAGER, HELPER], "four minutes after it finished again");
    for state in [AgentState::Waiting, AgentState::Error] {
        says(cx, &workspace, HELPER, state);
        after(cx, handle, &workspace, 2 * 60 * 60);
        assert_eq!(panes(cx, &workspace), [MANAGER, HELPER], "{state:?}: it wants a look, not a close");
    }
}

#[gpui_kit::test]
fn a_finished_agent_that_no_manager_started_is_never_closed(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _clock) = open(cx, HelpersClose::After5, &[], &[OTHER]);
    says(cx, &workspace, OTHER, AgentState::Done);
    unread(cx, &workspace, OTHER, false);
    after(cx, handle, &workspace, 3 * 60 * 60);
    assert_eq!(panes(cx, &workspace), [MANAGER, OTHER], "it is the person's own agent, and the setting is about helpers");
}

#[gpui_kit::test]
fn a_helper_that_stands_beside_another_pane_keeps_its_tab_though_both_have_finished(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _clock) = open(cx, HelpersClose::After5, &[&[HELPER, OTHER]], &[]);
    for pane in [HELPER, OTHER] {
        says(cx, &workspace, pane, AgentState::Done);
        unread(cx, &workspace, pane, false);
    }
    after(cx, handle, &workspace, 3 * 60 * 60);
    assert_eq!(panes(cx, &workspace), [MANAGER, HELPER, OTHER], "a tab that holds two panes is not the helper's to close");
}
