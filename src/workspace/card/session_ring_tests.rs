//! How far an agent has come (b3717, his A1065a-b), read from the plan of its turn or from the number its program writes: the numbers are logic and are pinned. The ring that the rows of the
//! Sessions panel wore round their dots, the test of the way round it was painted and the one that read its box in a row are gone with the panel (his A1089a, rule 8: a ring's place and
//! look is LOOK, and the rows at work have no place in the list's group `Earlier`).

use super::progress_ring::{fraction, fraction_of};
use super::*;

fn agent(look: rail::Look, plan: Option<(usize, usize)>, key: rail::Key) -> rail::Agent {
    rail::Agent {
        key,
        name: "Claude Code".to_string(),
        seat: None,
        place: None,
        look,
        message: None,
        task: None,
        activity: None,
        for_secs: 0,
        guessed: false,
        silence: None,
        subagents: Vec::new(),
        mark: crate::mark::Mark::default(),
        outside: None,
        how: None,
        plan,
        gone: None,
    }
}

#[test]
fn a_plan_is_read_before_the_number_of_a_program_and_neither_runs_past_its_end() {
    assert_eq!(fraction_of(Some((3, 4)), Some(10)), Some(0.75), "the plan is what the agent itself means by how far it has come");
    assert_eq!(fraction_of(Some((0, 5)), None), Some(0.0), "a plan with no step done is a ring with nothing gone round it, not no ring");
    assert_eq!(fraction_of(Some((9, 5)), None), Some(1.0), "a plan past its end is its end");
    assert_eq!(fraction_of(Some((0, 0)), Some(40)), Some(0.4), "a plan with no steps says nothing, and the number of the program is read instead");
    assert_eq!(fraction_of(Some((0, 0)), None), None, "a plan with no steps and no number says nothing");
    assert_eq!(fraction_of(None, Some(250)), Some(1.0), "a number past a hundred is the end");
    assert_eq!(fraction_of(None, Some(0)), Some(0.0), "a program that says nought per cent has said a number");
    assert_eq!(fraction_of(None, None), None);
}

#[test]
fn only_an_agent_that_works_or_waits_wears_the_ring_and_the_plan_comes_before_its_number() {
    // The slot of the numbers belongs to the thread of the test, and the key is one that no pane of any other test has.
    let key: rail::Key = (Some("ring-test".to_string()), 7);
    rail::set_progress(&key, Some(60));
    let wears = |look: rail::Look, plan: Option<(usize, usize)>| fraction(&agent(look, plan, key.clone()));

    assert_eq!(wears(rail::Look::Working, None), Some(0.6), "an agent at work in a terminal wears the number its program writes");
    assert_eq!(wears(rail::Look::Working, Some((1, 4))), Some(0.25), "the plan of its turn is read first");
    assert_eq!(wears(rail::Look::Waiting, None), Some(0.6), "an agent that waits for the person keeps how far it had come");
    for look in [rail::Look::Done, rail::Look::Error, rail::Look::Idle] {
        assert_eq!(wears(look, Some((1, 4))), None, "{look:?}: the dot alone says how it stands, and no ring is left over it");
    }
    rail::set_progress(&key, None);
    assert_eq!(wears(rail::Look::Working, None), None, "no plan and no number: the dot is what it always was");
}
