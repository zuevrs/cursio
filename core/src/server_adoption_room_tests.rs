//! The caps on helpers, asked on their own (`fix94`, t2, backlog b281). `check_adoption` asks them last, after the circle and the depth; a window that
//! has only some of the panes asks `adoption_room` alone, over the relations it can build, before it lets a tab be dropped on a Manager. The window
//! used to count every live child of the Manager against `max_children` while the server counts only the helpers at work (fix92), so it refused a
//! drop on a Manager full of finished helpers that the server would have allowed. These tests pin the one rule that both ask, and the number that
//! its refusal names, which the window reads back to say the same words as the server.

use super::*;

/// The Manager that the pane is dropped on (a pane's number is the key of stores that every test of the binary shares, so these are unusual).
const MANAGER: u32 = 4800;
const CARRIED: u32 = 4899;

fn orch(max_children: u32) -> config::OrchestrationConfig {
    config::OrchestrationConfig { enabled: true, max_depth: 1, max_children, max_tab_panes: 8, ..Default::default() }
}

/// A pane under the Manager.
fn under(id: u32, is_agent: bool, state: Option<AgentState>, exited: Option<i32>) -> Relation {
    Relation { id, parent: Some(MANAGER), is_agent, state, exited }
}

/// The carried pane, which is somewhere else (under no one) until it is dropped.
fn carried(is_agent: bool, state: Option<AgentState>, exited: Option<i32>) -> Relation {
    Relation { id: CARRIED, parent: None, is_agent, state, exited }
}

/// `n` helpers of the Manager that say `state`, numbered from 4801.
fn helpers(n: u32, state: Option<AgentState>) -> Vec<Relation> {
    (0..n).map(|at| under(MANAGER + 1 + at, true, state, None)).collect()
}

fn room(max_children: u32, family: &[Relation], this: &Relation) -> Result<(), String> {
    adoption_room(&orch(max_children), family, this, MANAGER)
}

#[test]
fn a_manager_whose_helpers_at_work_fill_max_children_takes_no_agent_that_is_at_work() {
    let working = Some(AgentState::Working);
    for state in [working, Some(AgentState::Waiting), None] {
        let said = room(2, &helpers(2, state), &carried(true, working, None)).expect_err("two at work are the whole of `max_children`");
        assert!(said.contains("already started 2 agents") && said.contains("`orchestration.max_children`"), "{said}");
    }
    assert_eq!(room(3, &helpers(2, working), &carried(true, working, None)), Ok(()), "room for one more: it is let through");
}

#[test]
fn a_manager_full_of_finished_helpers_takes_one_more() {
    // The window counted these as live children and refused. Finished helpers, done or failed, take no place of `max_children`.
    for state in [AgentState::Done, AgentState::Error] {
        assert_eq!(room(2, &helpers(2, Some(state)), &carried(true, Some(AgentState::Working), None)), Ok(()), "{state:?}");
    }
    // Neither does a pane that is no agent (a shell), nor one that has ended.
    let shells: Vec<Relation> = (0..2).map(|at| under(MANAGER + 1 + at, false, None, None)).collect();
    assert_eq!(room(2, &shells, &carried(true, None, None)), Ok(()), "a shell takes no place");
    let ended: Vec<Relation> = (0..2).map(|at| under(MANAGER + 1 + at, true, Some(AgentState::Working), Some(0))).collect();
    assert_eq!(room(2, &ended, &carried(true, None, None)), Ok(()), "a pane that has ended takes no place");
}

#[test]
fn a_pane_that_is_not_at_work_itself_joins_a_full_manager_but_not_past_the_second_ceiling() {
    let working = Some(AgentState::Working);
    // A shell and an agent that is done are not in the first count, as they are not when they are started: they come in while the Manager is
    // full of helpers at work, and take a place of the second ceiling only (four times `max_children`).
    let family = helpers(2, working);
    assert_eq!(room(2, &family, &carried(false, None, None)), Ok(()), "a shell is let in");
    assert_eq!(room(2, &family, &carried(true, Some(AgentState::Done), None)), Ok(()), "so is an agent that is done");
    // Eight panes kept open is the second ceiling of two: the ninth is refused, whatever it is.
    let mut open = helpers(2, working);
    open.extend((0..6).map(|at| under(MANAGER + 10 + at, true, Some(AgentState::Done), None)));
    let said = room(2, &open, &carried(false, None, None)).expect_err("eight kept open is all there may be");
    assert!(said.contains("already started 8 agents and keeps all of them open"), "{said}");
    assert_eq!(refusal_count(&said), Some(8));
    // A carried pane that has ended takes no room at all.
    assert_eq!(room(2, &open, &carried(true, Some(AgentState::Working), Some(1))), Ok(()));
}

#[test]
fn the_number_that_a_refusal_of_the_caps_names_is_read_back_from_both_of_them() {
    let working = Some(AgentState::Working);
    let at_work = room(6, &helpers(6, working), &carried(true, working, None)).expect_err("full");
    assert_eq!(refusal_count(&at_work), Some(6), "{at_work}");
    let mut kept = helpers(1, working);
    kept.extend((0..23).map(|at| under(MANAGER + 10 + at, true, Some(AgentState::Done), None)));
    let kept_open = room(6, &kept, &carried(false, None, None)).expect_err("24 kept open is the second ceiling of six");
    assert_eq!(refusal_count(&kept_open), Some(24), "{kept_open}");
    assert_eq!(refusal_count("refused: a pane cannot go under itself"), None);
    assert_eq!(refusal_count("refused: pane 3 already started many agents"), None);
}

#[test]
fn the_server_and_a_window_that_asks_the_room_alone_say_the_same() {
    // `check_adoption` ends with the very question that the window asks, so the two never count differently: the same family, the same answer.
    let working = Some(AgentState::Working);
    let mut family = vec![Relation { id: MANAGER, parent: None, is_agent: true, state: working, exited: None }];
    family.extend(helpers(2, working));
    family.push(carried(true, working, None));
    let this = carried(true, working, None);
    for max_children in [1, 2, 3] {
        assert_eq!(
            check_adoption(&orch(max_children), &family, CARRIED, MANAGER),
            room(max_children, &family, &this),
            "max_children {max_children}"
        );
    }
}
