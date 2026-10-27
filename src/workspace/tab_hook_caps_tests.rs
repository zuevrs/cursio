//! What the window says of the cap on a Manager's helpers before a tab is dropped on it (`fix94`, t2, backlog b281). The window counted every live
//! child of the Manager against `max_children` and refused a drop that the server allows since fix92, which counts only the helpers at work: a
//! Manager full of finished helpers took no more in the window and took one more at the server. Now the window asks the server's own rule
//! (`server::adoption_room`) over the panes it knows, and each side is pinned here: a Manager full of helpers at work refuses in words, before
//! anything is asked of the server, and one full of helpers that are done lets the drop go to the server, which allows it.
//!
//! A child module of the tests of the drop (`tab_hook_tests.rs`): it takes the window of that file, its `world` of four tabs and its helpers.

use super::*;
use crate::wire::{AgentState, PaneStatus};

/// What an agent that says `state` has told the window.
fn said(state: AgentState) -> PaneStatus {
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

/// `pane` is a helper of `manager` that says `state` (`None`: it has said nothing yet, an agent that is still starting).
fn helper_of(cx: &mut TestAppContext, opened: &Opened, pane: PaneId, manager: PaneId, state: Option<AgentState>) {
    cx.update(|cx| {
        let ws = opened.2.read(cx);
        ws.session.set_parent_for_test(pane, Some(manager));
        ws.panes[&pane].terminal.clone().update(cx, |terminal, _| terminal.status = state.map(said));
    });
}

/// The most helpers at work that a Manager may have.
fn allow(cx: &mut TestAppContext, opened: &Opened, max_children: u32) {
    cx.update_window(opened.1, |_, _, cx| opened.2.update(cx, |ws, _| ws.config.orchestration.max_children = max_children)).unwrap();
}

/// What a drop of the tab at `from` on the row at `at` would meet: the block that the window sees, if any.
fn block_of(cx: &mut TestAppContext, opened: &Opened, from: usize, at: usize) -> Option<Why> {
    cx.update(|cx| {
        let ws = opened.2.read(cx);
        ws.hook_facts(ws.tabs[from].id, at, cx).expect("the facts of the drop").block
    })
}

#[gpui_kit::test]
fn a_drop_on_a_manager_full_of_helpers_at_work_is_refused_in_words_before_the_server_is_asked(cx: &mut TestAppContext) {
    let world = world(cx, 9610);
    allow(cx, &world.opened, 1);
    helper_of(cx, &world.opened, world.plain, world.lead, Some(AgentState::Working));
    drop_on(cx, &world, 1, 0, 0.5, true);
    assert_eq!(asking(cx, &world), None, "an add that the caps of the server refuse is not asked of it");
    let said = note(cx, &world).expect("the foot says why");
    assert!(said.starts_with("Not added to ") && said.contains("1 agent already") && said.contains("Settings"), "{said}");
}

#[gpui_kit::test]
fn a_drop_on_a_manager_full_of_helpers_that_are_done_goes_to_the_server_which_allows_it(cx: &mut TestAppContext) {
    let world = world(cx, 9620);
    allow(cx, &world.opened, 1);
    // The window counted this helper as a live child and refused, though a helper that is done takes no place of `max_children`.
    helper_of(cx, &world.opened, world.plain, world.lead, Some(AgentState::Done));
    drop_on(cx, &world, 1, 0, 0.5, true);
    assert_eq!(asking(cx, &world), Some((world.codex, world.lead)), "the window lets it go to the server");
    assert_eq!(note(cx, &world), None, "and says nothing against it");
}

#[gpui_kit::test]
fn a_helper_that_has_said_nothing_yet_takes_its_place_as_it_does_at_the_server(cx: &mut TestAppContext) {
    let world = world(cx, 9630);
    allow(cx, &world.opened, 1);
    // An agent that has not said a word is starting, and a Manager counts it at work: the window and the server read it the same way.
    helper_of(cx, &world.opened, world.plain, world.lead, None);
    assert!(matches!(block_of(cx, &world.opened, 1, 0), Some(Why::Full { count: 1, .. })));
    // The word it says then is what it is: failed, it takes no place.
    helper_of(cx, &world.opened, world.plain, world.lead, Some(AgentState::Error));
    assert_eq!(block_of(cx, &world.opened, 1, 0), None);
}

#[gpui_kit::test]
fn a_shell_or_a_pane_that_has_ended_under_a_manager_takes_no_place_of_max_children(cx: &mut TestAppContext) {
    let world = world(cx, 9640);
    allow(cx, &world.opened, 1);
    // A plain shell that the Manager opened: no agent is in it. Its only live child is that shell, so there is room for the carried agent.
    helper_of(cx, &world.opened, world.shell, world.lead, None);
    assert_eq!(block_of(cx, &world.opened, 1, 0), None, "a shell is no helper at work");
    // An agent at work that ended: its pane is no live child.
    helper_of(cx, &world.opened, world.plain, world.lead, Some(AgentState::Working));
    assert!(matches!(block_of(cx, &world.opened, 1, 0), Some(Why::Full { .. })), "at work, it fills the place");
    cx.update(|cx| world.workspace().read(cx).panes[&world.plain].terminal.clone().update(cx, |terminal, _| terminal.exited = Some(0)));
    assert_eq!(block_of(cx, &world.opened, 1, 0), None, "ended, it takes none");
}

#[gpui_kit::test]
fn the_panes_that_a_manager_keeps_open_are_held_to_four_times_max_children_even_when_all_are_done(cx: &mut TestAppContext) {
    // The Manager, the agent that is carried, and five helpers under it that have finished: `max_children` of 1 lets four stay open.
    let (lead, carried, helpers) = (9701, 9702, [9703, 9704, 9705, 9706, 9707]);
    let all: Vec<PaneId> = std::iter::once(lead).chain(std::iter::once(carried)).chain(helpers).collect();
    let rows: Vec<Vec<PaneId>> = all.iter().map(|id| vec![*id]).collect();
    let rows: Vec<&[PaneId]> = rows.iter().map(Vec::as_slice).collect();
    let opened = open(cx, (1320.0, 836.0), &rows, &all);
    cx.update(|cx| opened.2.read(cx).session.set_manager(lead, true));
    allow(cx, &opened, 1);
    for helper in &helpers[..3] {
        helper_of(cx, &opened, *helper, lead, Some(AgentState::Done));
    }
    assert_eq!(block_of(cx, &opened, 1, 0), None, "three kept open are under the four of the second ceiling");
    helper_of(cx, &opened, helpers[3], lead, Some(AgentState::Done));
    assert!(matches!(block_of(cx, &opened, 1, 0), Some(Why::Full { count: 4, .. })), "four kept open are all that there may be, though none is at work");
}
