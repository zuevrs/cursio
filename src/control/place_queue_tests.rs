//! A start that the helpers at work refused waits for a place and gives the refusal back when none comes (`place_queue`). The loop is driven with a script of answers and a pause that only
//! counts, so no clock and no server is needed; the refusals are the real ones, made by the caps' own check. The order among starts that wait together is a script too (`Scripted`): how
//! many starts stand before this one at each look.

use super::place_line::{Order, Unordered};
use super::place_queue::{LOOK_EVERY, PATIENCE, TOOL_PATIENCE, patience_of, wait_in_turn};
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
    run_in_turn(&mut Unordered, patience, script)
}

/// The same for a start that keeps `order` among the others that wait for the same place.
fn run_in_turn(order: &mut dyn Order, patience: Duration, script: Vec<Result<u32, String>>) -> Run {
    let mut answers = script.into_iter();
    let (mut attempts, mut pauses, mut said) = (0, Vec::new(), Vec::new());
    let result = wait_in_turn(
        order,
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

/// An order that is a script: at each look it says how many starts stand before this one, and the start may try when none does.
struct Scripted {
    before: Vec<usize>,
    looks: usize,
    standing: usize,
    refused: usize,
}

impl Scripted {
    fn of(before: Vec<usize>) -> Scripted {
        Scripted { before, looks: 0, standing: 0, refused: 0 }
    }
}

impl Order for Scripted {
    fn may_go(&mut self) -> bool {
        self.standing = self.before.get(self.looks).copied().unwrap_or(0);
        self.looks += 1;
        self.standing == 0
    }

    fn refused(&mut self) {
        self.refused += 1;
    }

    fn ahead(&self) -> usize {
        self.standing
    }
}

#[test]
fn a_start_with_others_before_it_does_not_try_until_it_is_the_first_and_says_how_many_go_before_it() {
    let mut order = Scripted::of(vec![2, 2, 1, 0]);
    let ran = run_in_turn(&mut order, PATIENCE, vec![Ok(5)]);
    assert_eq!(ran.result, Ok(5));
    assert_eq!(ran.attempts, 1, "it tried once, when it was the first");
    assert_eq!(ran.pauses, vec![LOOK_EVERY; 3], "and waited at each look before that");
    assert_eq!(ran.said.len(), 1, "it said once that it waits");
    assert!(ran.said[0].contains("2 starts") && ran.said[0].contains("asked before this one"), "{:?}", ran.said);
    assert_eq!(order.refused, 0, "a start that was never refused has no turn to hold");
}

#[test]
fn a_start_that_is_refused_when_its_turn_comes_holds_it_and_tries_again_at_the_next_look() {
    let mut order = Scripted::of(vec![0, 0, 0]);
    let ran = run_in_turn(&mut order, PATIENCE, vec![Err(full()), Err(full()), Ok(8)]);
    assert_eq!(ran.result, Ok(8));
    assert_eq!(ran.attempts, 3);
    assert_eq!(order.refused, 2, "each refusal was told to the order, which keeps the turn");
    assert_eq!(ran.said.len(), 1);
    assert!(ran.said[0].starts_with("2 helpers are at work"), "{:?}", ran.said);
}

#[test]
fn a_start_that_is_never_the_first_gives_up_in_its_patience_and_says_how_many_went_before_it() {
    let patience = Duration::from_secs(10);
    let mut order = Scripted::of(vec![3; 20]);
    let ran = run_in_turn(&mut order, patience, Vec::new());
    let message = ran.result.expect_err("its turn never came");
    assert!(message.starts_with("refused:"), "it is a refusal like the others, for the one who reads it: {message}");
    assert!(message.contains("10 seconds") && message.contains("3 starts"), "{message}");
    assert_eq!(ran.attempts, 0, "it never tried, and so was never told that a place was taken");
    assert_eq!(ran.pauses.iter().sum::<Duration>(), patience, "it waited as long as it said and no longer");
}

#[test]
fn a_start_that_was_refused_and_then_had_others_before_it_gives_the_servers_words_and_the_number_before_it() {
    let patience = Duration::from_secs(6);
    let refusal = full();
    let mut order = Scripted::of(vec![0, 2, 2, 2, 2, 2, 2, 2]);
    let ran = run_in_turn(&mut order, patience, vec![Err(refusal.clone())]);
    let message = ran.result.expect_err("no place came free");
    assert!(message.starts_with(&refusal), "the server's own words come first: {message}");
    assert!(message.contains("6 seconds") && message.contains("2 starts"), "{message}");
    assert!(waits_for_a_place(&message), "it is still the refusal of the helpers at work, by its shape");
    assert_eq!(ran.attempts, 1);
}

#[test]
fn a_start_that_waits_behind_others_says_again_each_minute_how_many_are_still_before_it() {
    // A look every two seconds: the looks at 0, 60 and 120 seconds each say it. The count is the one of the look.
    let mut before = vec![2; 60];
    before.extend([1; 30]);
    before.push(0);
    let mut order = Scripted::of(before);
    let ran = run_in_turn(&mut order, PATIENCE, vec![Ok(4)]);
    assert_eq!(ran.result, Ok(4));
    assert_eq!(ran.said.len(), 3, "{:?}", ran.said);
    assert!(ran.said[1].contains("2 starts before it"), "{:?}", ran.said);
    assert!(ran.said[2].contains("1 start before it"), "{:?}", ran.said);
}
