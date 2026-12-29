//! What the first run is for when the person has chosen: the plan, the write and the adapters of one agent or of nobody, and never of another. The rows are the stand-ins of the other
//! tests of this folder (no program is run, no file is read): what is compared is the plan and the agents that a write was asked for, which is the write set of the press and, with
//! `Plan::adapters`, the adapter requests of the card. The same on disk, in a home of the test's own, is `choice_disk_tests`.

use super::choice::{self, Choice, Written};
use super::plan::{self, Plan};
use super::{Agent, Standing};
use crate::firstrun::{Probe, Row};
use std::path::PathBuf;

fn row(agent: Agent, here: bool, signed_in: Option<bool>) -> Row {
    Row {
        agent,
        here,
        program: here.then(|| PathBuf::from("/stand-in")),
        probe: Probe::Answered { version: Some("1.0".into()), signed_in },
        hooks: if here { Standing::Open } else { Standing::Absent },
    }
}

/// An agent that is here and signed in.
fn ready(agent: Agent) -> Row {
    row(agent, true, Some(true))
}

/// An agent that is not on this Mac.
fn away(agent: Agent) -> Row {
    row(agent, false, None)
}

/// An agent that is here and says that it is signed out.
fn signed_out(agent: Agent) -> Row {
    row(agent, true, Some(false))
}

/// An agent whose program is here and cannot be run.
fn broken(agent: Agent) -> Row {
    Row { probe: Probe::Broken("its Node is not there".into()), ..ready(agent) }
}

/// Three agents that Continue can write for, one that is signed out and one that is not here.
fn some_here() -> Vec<Row> {
    vec![ready(Agent::Claude), ready(Agent::Codex), ready(Agent::Gemini), signed_out(Agent::Pi), away(Agent::Cursor)]
}

#[test]
fn until_the_screen_asks_the_one_switch_plans_every_agent_as_it_always_did() {
    let rows = some_here();
    assert_eq!(Choice::default(), Choice::Everyone);
    for on in [true, false] {
        assert_eq!(Choice::Everyone.plan(&rows, on), plan::plan(&rows, on), "the switch {on}");
    }
    let everyone = plan::plan(&rows, true).agents();
    assert!(everyone.len() >= 3 && !everyone.contains(&Agent::Pi) && !everyone.contains(&Agent::Cursor), "{everyone:?}");
    // Esc fetches the adapters of the agents that are here, as b4749 made it, and the switch is not asked.
    assert_eq!(Choice::Everyone.escape_plan(&rows), plan::plan(&rows, true));
    assert_eq!(Choice::Everyone.line(), None, "a card that has asked nothing says nothing of a choice");
}

#[test]
fn a_chosen_agent_is_the_only_one_planned_whoever_else_is_ready() {
    let rows = some_here();
    let planned = Choice::Agent(Agent::Codex).plan(&rows, true);
    assert_eq!(planned.agents(), [Agent::Codex]);
    assert_eq!(planned.adapters(), [Agent::Codex.spec().key], "its adapter is fetched, and the adapter of no other agent");
    assert_eq!(planned, plan::plan(&rows, true).only(&[Agent::Codex]), "what it is given is what its card says, as for anyone");
    assert!(plan::plan(&rows, true).adapters().contains(&Agent::Claude.spec().key), "the other choice would have fetched Claude Code's too");
}

#[test]
fn the_host_previews_only_the_chosen_agent() {
    struct Preview;
    impl crate::host::SetupPreview for Preview {
        type Output = Agent;

        fn would_put_in(&self, agent: Agent) -> Agent {
            agent
        }
    }

    let rows = some_here();
    let plan = Choice::Agent(Agent::Codex).plan(&rows, true);
    let preview = choice::changes(&plan, &Preview);
    assert_eq!(preview.len(), 1);
    assert_eq!(preview[0].put, Agent::Codex);
    assert!(choice::changes(&Choice::Nobody.plan(&rows, true), &Preview).is_empty());
}

#[test]
fn whichever_agent_is_chosen_the_plan_has_that_agent_and_no_other() {
    let rows: Vec<Row> = Agent::all().iter().copied().map(ready).collect();
    let everyone = plan::plan(&rows, true).agents();
    assert!(everyone.len() >= 5, "there are agents enough to be mistaken for each other: {everyone:?}");
    for &agent in Agent::all() {
        let planned = Choice::Agent(agent).plan(&rows, true);
        let only_it: Vec<Agent> = everyone.iter().copied().filter(|each| *each == agent).collect();
        assert_eq!(planned.agents(), only_it, "{}", agent.title());
        assert!(planned.adapters().iter().all(|key| *key == agent.spec().key), "{}: {:?}", agent.title(), planned.adapters());
        assert_eq!(Choice::Agent(agent).escape_plan(&rows), Plan::default(), "{}: Esc after a choice fetches nothing", agent.title());
        assert_eq!(Choice::Agent(agent).line(), Some(agent.title().to_string()));
    }
}

#[test]
fn the_choice_is_the_agent_and_not_the_place_of_its_row() {
    let mut rows = vec![ready(Agent::Claude), ready(Agent::Codex), ready(Agent::Gemini)];
    for _ in 0..3 {
        rows.rotate_left(1);
        for reversed in [false, true] {
            let mut rows = rows.clone();
            if reversed {
                rows.reverse();
            }
            for agent in [Agent::Claude, Agent::Codex, Agent::Gemini] {
                assert_eq!(Choice::Agent(agent).plan(&rows, true).agents(), [agent], "{} in the order {:?}", agent.title(), rows.iter().map(|row| row.agent).collect::<Vec<_>>());
            }
        }
    }
}

#[test]
fn a_late_answer_changes_how_the_agent_stands_and_never_which_agent_was_chosen() {
    let mut rows = vec![ready(Agent::Claude), signed_out(Agent::Codex)];
    let choice = Choice::Agent(Agent::Codex);
    assert_eq!(choice.plan(&rows, true), Plan::default(), "Codex is signed out: nothing is written, and the Claude Code that is ready does not stand in for it");
    // The sign-in is finished and the program answers again.
    rows[1].probe = Probe::Answered { version: Some("1.0".into()), signed_in: Some(true) };
    assert_eq!(choice.plan(&rows, true).agents(), [Agent::Codex]);
    // Another program answers late, and says what changes nothing about the choice.
    rows[0].probe = Probe::Answered { version: Some("1.0".into()), signed_in: Some(false) };
    assert_eq!(choice.plan(&rows, true).agents(), [Agent::Codex]);
    rows[0].probe = Probe::Silent;
    rows.reverse();
    assert_eq!(choice.plan(&rows, true).agents(), [Agent::Codex]);
    assert_eq!(choice, Choice::Agent(Agent::Codex));
}

#[test]
fn a_chosen_agent_that_cannot_be_set_up_has_a_plan_of_nothing_and_no_other_agent_takes_its_place() {
    for chosen in [away(Agent::Codex), signed_out(Agent::Codex), broken(Agent::Codex)] {
        let rows = vec![ready(Agent::Claude), chosen.clone(), ready(Agent::Gemini)];
        let planned = Choice::Agent(Agent::Codex).plan(&rows, true);
        assert_eq!(planned, Plan::default(), "{chosen:?}");
        assert!(planned.agents().is_empty() && planned.adapters().is_empty() && !planned.note());
    }
    // An agent that is not among the rows at all (the person took it off while the card was open) is the same.
    let rows = vec![ready(Agent::Claude), ready(Agent::Gemini)];
    assert_eq!(Choice::Agent(Agent::Codex).plan(&rows, true), Plan::default());
    // One that was only found is served, as for anybody: it has not said that it is signed out.
    let rows = vec![ready(Agent::Claude), row(Agent::Codex, true, None)];
    assert_eq!(Choice::Agent(Agent::Codex).plan(&rows, true).agents(), [Agent::Codex]);
}

#[test]
fn nobody_and_a_switch_that_is_off_plan_nothing_and_esc_fetches_nothing_after_a_choice() {
    let rows = some_here();
    assert_eq!(Choice::Nobody.plan(&rows, true), Plan::default());
    assert_eq!(Choice::Nobody.escape_plan(&rows), Plan::default());
    assert_eq!(Choice::Nobody.line(), Some("nobody".to_string()));
    for choice in [Choice::Everyone, Choice::Nobody, Choice::Agent(Agent::Claude)] {
        assert_eq!(choice.plan(&rows, false), Plan::default(), "{choice:?} with the switch off");
    }
}

#[test]
fn a_press_asks_the_writer_for_the_planned_agents_that_are_not_done_and_for_no_other() {
    let rows = some_here();
    let plan = Choice::Everyone.plan(&rows, true);
    let mut asked = Vec::new();
    let written = choice::write(&plan, &[Agent::Claude], |agent| {
        asked.push(agent);
        Vec::new()
    });
    let rest: Vec<Agent> = plan.agents().into_iter().filter(|agent| *agent != Agent::Claude).collect();
    assert_eq!(asked, rest, "Claude Code is done and is never written twice, and the signed out and the missing are never written");
    assert_eq!(written, Written { done: rest, failed: Vec::new() });
}

#[test]
fn a_failed_agent_is_asked_again_by_the_next_press_and_the_done_ones_are_not() {
    let rows = some_here();
    let plan = Choice::Everyone.plan(&rows, true);
    let mut first = Vec::new();
    let written = choice::write(&plan, &[], |agent| {
        first.push(agent);
        if agent == Agent::Codex { vec!["Codex: its settings could not be written".to_string()] } else { Vec::new() }
    });
    assert_eq!(first, plan.agents());
    assert_eq!(written.failed, [(Agent::Codex, vec!["Codex: its settings could not be written".to_string()])]);
    assert!(written.done.contains(&Agent::Claude) && !written.done.contains(&Agent::Codex));
    let mut second = Vec::new();
    let again = choice::write(&plan, &written.done, |agent| {
        second.push(agent);
        Vec::new()
    });
    assert_eq!(second, [Agent::Codex], "only the one that failed is tried again");
    assert_eq!(again, Written { done: vec![Agent::Codex], failed: Vec::new() });
}

#[test]
fn a_press_for_a_chosen_agent_asks_the_writer_for_that_agent_and_for_no_other() {
    let rows: Vec<Row> = Agent::all().iter().copied().map(ready).collect();
    let everyone = plan::plan(&rows, true).agents();
    for &chosen in Agent::all() {
        let mut asked = Vec::new();
        let plan = Choice::Agent(chosen).plan(&rows, true);
        choice::write(&plan, &[], |agent| {
            asked.push(agent);
            Vec::new()
        });
        let expected: Vec<Agent> = everyone.iter().copied().filter(|each| *each == chosen).collect();
        assert_eq!(asked, expected, "{}", chosen.title());
        // A second press, with that agent done, asks for nobody.
        let mut again = Vec::new();
        choice::write(&plan, &expected, |agent| {
            again.push(agent);
            Vec::new()
        });
        assert!(again.is_empty(), "{}: {again:?}", chosen.title());
    }
}

#[test]
fn nobody_is_never_written_for_even_with_every_agent_ready() {
    let rows: Vec<Row> = Agent::all().iter().copied().map(ready).collect();
    let mut asked = Vec::new();
    let written = choice::write(&Choice::Nobody.plan(&rows, true), &[], |agent| {
        asked.push(agent);
        Vec::new()
    });
    assert!(asked.is_empty() && written == Written::default(), "{asked:?}");
}
