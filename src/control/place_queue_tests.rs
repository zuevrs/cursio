//! A start that the helpers at work refused waits for a place and gives the refusal back when none comes (`place_queue`). The loop is driven with a script of answers and a pause that only
//! counts, so no clock and no server is needed; the refusals are the real ones, made by the caps' own check.

use super::place_queue::{LOOK_EVERY, PATIENCE, TOOL_PATIENCE, patience_of, wait_for_a_place};
use crate::config::OrchestrationConfig;
use crate::server::{Relation, check_orchestration_caps, waits_for_a_place};
use crate::wire::AgentState;
use std::time::Duration;

const MANAGER: u32 = 1;

fn config(max_children: u32) -> OrchestrationConfig {
    OrchestrationConfig { enabled: true, max_depth: 2, max_children, max_tab_panes: 8, ..Default::default() }
}

fn manager() -> Relation {
    Relation { id: MANAGER, parent: None, exited: None, is_agent: true, state: None }
}

fn helper(id: u32, state: Option<AgentState>) -> Relation {
    Relation { id, parent: Some(MANAGER), exited: None, is_agent: true, state }
}

/// What the server says to a start under a Manager whose two places both hold a helper at work.
fn full() -> String {
    let relations = [manager(), helper(2, Some(AgentState::Working)), helper(3, None)];
    check_orchestration_caps(&config(2), &relations, Some(MANAGER)).unwrap_err()
}

/// What it says when the helpers are finished but kept open, and fill the second ceiling.
fn kept_open() -> String {
    let mut relations = vec![manager()];
    relations.extend((2..=5).map(|id| helper(id, Some(AgentState::Done))));
    check_orchestration_caps(&config(1), &relations, Some(MANAGER)).unwrap_err()
}

/// What it says when agents may not start agents at all.
fn switched_off() -> String {
    check_orchestration_caps(&OrchestrationConfig { enabled: false, ..config(2) }, &[manager()], Some(MANAGER)).unwrap_err()
}

/// A start that is given `script` as its answers, one for each time it is made; `pauses` and `said` are what the wait did meanwhile.
struct Run {
    result: Result<u32, String>,
    attempts: usize,
    pauses: Vec<Duration>,
    said: Vec<String>,
}

fn run(patience: Duration, script: Vec<Result<u32, String>>) -> Run {
    let mut answers = script.into_iter();
    let (mut attempts, mut pauses, mut said) = (0, Vec::new(), Vec::new());
    let result = wait_for_a_place(
        patience,
        || {
            attempts += 1;
            answers.next().expect("the start was made more often than the script has answers")
        },
        |pause| pauses.push(pause),
        |words| said.push(words.to_string()),
    );
    Run { result, attempts, pauses, said }
}

#[test]
fn only_the_refusal_of_the_helpers_at_work_is_one_that_a_wait_mends() {
    assert!(waits_for_a_place(&full()));
    assert!(!waits_for_a_place(&kept_open()), "finished helpers that are kept open stay until they are closed: waiting frees nothing");
    assert!(!waits_for_a_place(&switched_off()));
    for other in ["", "pane 3 is gone", "a pane is already called review", "the server answered something else"] {
        assert!(!waits_for_a_place(other), "{other:?}");
    }
}

#[test]
fn a_start_that_is_not_refused_does_not_wait() {
    let ran = run(PATIENCE, vec![Ok(7)]);
    assert_eq!(ran.result, Ok(7));
    assert_eq!((ran.attempts, ran.pauses.len(), ran.said.len()), (1, 0, 0));
}

#[test]
fn a_start_refused_for_want_of_a_place_goes_by_itself_when_one_is_free() {
    let ran = run(Duration::from_secs(300), vec![Err(full()), Err(full()), Err(full()), Ok(9)]);
    assert_eq!(ran.result, Ok(9));
    assert_eq!(ran.attempts, 4);
    assert_eq!(ran.pauses, vec![LOOK_EVERY; 3], "it looked again after each refusal, at the pace it keeps");
    assert_eq!(ran.said.len(), 1, "it said once that it waits");
    assert!(ran.said[0].contains('2'), "and said how many places were taken: {:?}", ran.said);
}

#[test]
fn a_start_that_waits_says_so_again_each_minute() {
    // A look every two seconds: the refusals at 0, 60 and 120 seconds each say it, and the ones between do not.
    let mut script: Vec<Result<u32, String>> = (0..61).map(|_| Err(full())).collect();
    script.push(Ok(4));
    let ran = run(PATIENCE, script);
    assert_eq!(ran.result, Ok(4));
    assert_eq!(ran.pauses.len(), 61);
    assert_eq!(ran.said.len(), 3);
}

#[test]
fn the_refusals_that_no_wait_mends_and_every_other_fault_are_given_back_at_once() {
    for message in [kept_open(), switched_off(), "pane 3 is gone".to_string(), "the server hung up".to_string()] {
        let ran = run(PATIENCE, vec![Err(message.clone())]);
        assert_eq!(ran.result, Err(message));
        assert_eq!((ran.attempts, ran.pauses.len(), ran.said.len()), (1, 0, 0));
    }
}

#[test]
fn a_start_that_gets_no_place_in_its_patience_gives_the_refusal_back_and_says_how_long_it_waited() {
    let patience = Duration::from_secs(10);
    let refusal = full();
    let ran = run(patience, (0..8).map(|_| Err(refusal.clone())).collect());
    let message = ran.result.expect_err("no place came free");
    assert!(message.starts_with(&refusal), "the server's own words come first: {message}");
    assert!(message.len() > refusal.len(), "and the time it waited after them");
    assert!(waits_for_a_place(&message), "it is still the refusal of the helpers at work, to whoever reads it by its shape");
    assert_eq!(ran.pauses.iter().sum::<Duration>(), patience, "it waited as long as it said and no longer");
    assert_eq!(ran.attempts, ran.pauses.len() + 1);
}

#[test]
fn a_call_of_an_agents_tool_is_held_to_less_than_a_person_is() {
    assert_eq!(patience_of(false), PATIENCE);
    assert_eq!(patience_of(true), TOOL_PATIENCE);
    assert!(TOOL_PATIENCE < PATIENCE);
}
