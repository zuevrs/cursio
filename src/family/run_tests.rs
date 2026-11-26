//! What the card of the agents knows of the run that an agent keeps with `cursio workflow` (b2778): when the run brings a card, which run is shown, what the head and the second line say of it,
//! and that its words are the agent's own and lose a key as the words of a pane do. A plain function of the bar, so no window is opened; what the window draws of it is
//! `chat_ui/window_tests/family_run.rs`'s.

use super::*;
use crate::rail::Look;
use crate::wire::{WorkflowCall, WorkflowPhase};

fn kin(pane: u32, name: &str, look: Look) -> Kin {
    Kin { pane, name: name.into(), look, said: None, offers: None, how: None, mark: None, held: None }
}

fn run(id: u64, state: RunState) -> WorkflowRun {
    WorkflowRun { id, title: format!("Release {id}"), state, pane: Some(1), ..WorkflowRun::default() }
}

fn phase(title: &str, step: RunStep) -> WorkflowPhase {
    WorkflowPhase { title: title.into(), step }
}

fn call(name: &str) -> WorkflowCall {
    WorkflowCall { pane: None, name: name.into(), agent: None, phase: None, how: None, said: None }
}

#[test]
fn a_run_that_is_not_over_brings_a_card_with_no_helper_and_one_that_is_over_does_not() {
    let nobody = |runs: Vec<WorkflowRun>| Bar::new(Vec::new(), None).with_runs(runs);
    assert!(nobody(Vec::new()).is_empty());
    assert!(!nobody(vec![run(1, RunState::Running)]).is_empty(), "a run that works is shown");
    assert!(!nobody(vec![run(1, RunState::Interrupted)]).is_empty(), "so is one that waits to be taken up again");
    for over in [RunState::Done, RunState::Failed, RunState::Stopped] {
        let bar = nobody(vec![run(1, over)]);
        assert!(bar.is_empty(), "{over:?} brings no card of its own");
        assert!(bar.shown_run().is_none() && bar.open_run().is_none(), "{over:?}: nothing is shown where nothing else is");
    }
}

#[test]
fn a_run_that_is_over_is_shown_in_the_card_that_the_helpers_or_a_refusal_bring() {
    let done = vec![run(3, RunState::Done)];
    let with_helper = Bar::new(vec![kin(4, "builder", Look::Done)], None).with_runs(done.clone());
    assert_eq!(with_helper.shown_run().map(|run| run.id), Some(3), "the card is there for the helpers, and says how the run came out");
    assert!(with_helper.open_run().is_none(), "though it is not open");
    let refused = Bar::new(Vec::new(), Some("no room for another agent".into())).with_runs(done);
    assert_eq!(refused.shown_run().map(|run| run.id), Some(3));
}

#[test]
fn the_run_that_is_shown_is_the_newest_that_is_open_and_not_a_newer_one_that_ended() {
    // The server tells the newest first.
    let bar = Bar::new(vec![kin(4, "builder", Look::Working)], None).with_runs(vec![run(4, RunState::Done), run(3, RunState::Running), run(2, RunState::Interrupted)]);
    assert_eq!(bar.open_run().map(|run| run.id), Some(3));
    assert_eq!(bar.shown_run().map(|run| run.id), Some(3), "a run that works is what the person looks for, before one that ended later");
}

#[test]
fn the_head_of_a_card_with_only_a_run_names_the_run_and_a_refusal_comes_before_it() {
    let bar = Bar::new(Vec::new(), None).with_runs(vec![run(2, RunState::Interrupted)]);
    let head = bar.head();
    assert!(head.contains("Release 2") && head.contains(&run_state_words(RunState::Interrupted)), "the run's name and how it stands: {head}");
    assert_eq!(bar.folded_head(), head, "nothing asks, so the folded head is the head");
    let refused = Bar::new(Vec::new(), Some("no room for another agent".into())).with_runs(vec![run(2, RunState::Running)]);
    assert_eq!(refused.head(), "no room for another agent", "what went wrong is told before what stands");
}

#[test]
fn the_head_of_a_card_with_helpers_counts_the_helpers_whether_a_run_is_shown_or_not() {
    let kids = || vec![kin(4, "builder", Look::Working), kin(5, "tester", Look::Waiting)];
    let plain = Bar::new(kids(), None);
    let with = Bar::new(kids(), None).with_runs(vec![run(2, RunState::Running)]);
    assert_eq!(with.head(), plain.head());
    assert_eq!(with.folded_head(), plain.folded_head());
    assert_eq!(with.standing(), plain.standing(), "and the run does not count as a helper at work");
}

#[test]
fn every_state_of_a_run_has_its_own_word_and_the_look_of_an_agent_that_stands_the_same_way() {
    let states = [RunState::Running, RunState::Interrupted, RunState::Done, RunState::Failed, RunState::Stopped];
    let words: Vec<String> = states.iter().map(|state| run_state_words(*state)).collect();
    for (at, word) in words.iter().enumerate() {
        assert!(!word.is_empty(), "{:?} has a word", states[at]);
        assert!(!words[..at].contains(word), "{:?} says what another state says: {words:?}", states[at]);
    }
    assert_eq!(states.map(run_look), [Look::Working, Look::Waiting, Look::Done, Look::Error, Look::Idle]);
    // What is open is exactly what is at work or waits for the person.
    assert!(states.iter().all(|state| state.is_open() == matches!(run_look(*state), Look::Working | Look::Waiting)));
}

#[test]
fn the_second_line_of_a_run_says_the_phase_it_is_at_and_how_many_helpers_it_started() {
    let mut at_build = run(2, RunState::Running);
    assert_eq!(run_says(&at_build), None, "no phase and no helper: nothing is made up");
    at_build.phases = vec![phase("Plan", RunStep::Done), phase("Build", RunStep::Running), phase("Ship", RunStep::Waiting)];
    let says = run_says(&at_build).expect("it is at a phase");
    assert!(says.contains("Build") && !says.contains("Plan") && !says.contains("Ship"), "only the phase that is at work: {says}");
    assert!(says.contains('2') && says.contains('3'), "which of how many: {says}");
    at_build.calls = vec![call("builder"), call("tester")];
    let both = run_says(&at_build).expect("a phase and helpers");
    assert!(both.starts_with(&says) && both.len() > says.len() && both.contains('2'), "the helpers come after the phase: {both}");
    // Helpers and no phase at work (a run that named none, or one whose phases are all done).
    let mut helpers_only = run(3, RunState::Running);
    helpers_only.calls = vec![call("builder")];
    assert!(run_says(&helpers_only).is_some_and(|says| says.contains('1')));
    helpers_only.phases = vec![phase("Plan", RunStep::Done)];
    assert!(run_says(&helpers_only).is_some_and(|says| !says.contains("Plan")), "a phase that is done is not where it is at");
}

#[test]
fn the_agents_own_words_in_a_run_lose_a_key_before_the_card_has_them() {
    let key = "Authorization: Bearer abcdef0123456789";
    let mut dirty = run(2, RunState::Failed);
    dirty.title = format!("Deploy with {key}");
    dirty.said = Some(format!("stopped at {key}"));
    dirty.phases = vec![phase(&format!("Push {key}"), RunStep::Running)];
    dirty.calls = vec![WorkflowCall { name: format!("agent {key}"), said: Some(format!("saw {key}")), ..call("x") }];
    let bar = Bar::new(Vec::new(), None).with_runs(vec![dirty]);
    let shown = &bar.runs[0];
    let words = [shown.title.clone(), shown.said.clone().unwrap_or_default(), shown.phases[0].title.clone(), shown.calls[0].name.clone(), shown.calls[0].said.clone().unwrap_or_default()];
    for said in words {
        assert!(!said.contains("abcdef0123456789"), "the key is taken out: {said}");
    }
    assert!(shown.title.starts_with("Deploy with"), "and the rest of the words stands: {}", shown.title);
}
