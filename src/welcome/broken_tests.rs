//! An agent whose program is here and cannot be run: it is not "no agent found", it is not signed out, and it is not served; it has its own dot, its own line and a place in the legend.

use super::plan::{self, Colour, Dot};
use super::stand::Stand;
use super::{Agent, Standing};
use crate::firstrun::{Probe, Row};

fn row(agent: Agent, here: bool, probe: Probe) -> Row {
    Row { agent, here, program: None, probe, hooks: Standing::Done }
}

fn broken(agent: Agent) -> Row {
    row(agent, true, Probe::Broken("it ended with exit code 127".into()))
}

fn answered(agent: Agent, signed_in: Option<bool>) -> Row {
    row(agent, true, Probe::Answered { version: Some("1.0".into()), signed_in })
}

#[test]
fn a_program_that_cannot_be_run_is_found_and_is_not_served_and_has_its_line_only_when_nothing_else_has_the_place() {
    let alone = plan::readiness(&[broken(Agent::Pi), row(Agent::Claude, false, Probe::Pending)]);
    assert!(!alone.none_found(), "it is here: the line that says that none was found would be false of it");
    assert!(!alone.serves());
    assert_eq!(alone.sign_in_only(), None);
    assert_eq!(alone.broken_only(), Some(&[Agent::Pi][..]));
    assert_eq!(plan::served(&[broken(Agent::Pi)]), Vec::<Agent>::new(), "Continue writes nothing for a program that does not run");
    assert!(plan::plan(&[broken(Agent::Pi)], true).agents().is_empty());

    let with_a_ready_one = plan::readiness(&[broken(Agent::Pi), answered(Agent::Claude, Some(true))]);
    assert!(with_a_ready_one.serves());
    assert_eq!(with_a_ready_one.broken_only(), None, "the switch has the place, and the dots say it");

    let with_one_to_sign_in = plan::readiness(&[broken(Agent::Pi), answered(Agent::Codex, Some(false))]);
    assert_eq!(with_one_to_sign_in.sign_in_only(), Some(&[Agent::Codex][..]), "the line of the sign-in has the place");
    assert_eq!(with_one_to_sign_in.broken_only(), None);

    assert!(plan::readiness(&[row(Agent::Pi, false, Probe::Pending)]).none_found(), "an agent that is not here is not found");
}

#[test]
fn the_dot_of_a_program_that_cannot_be_run_is_red_and_says_the_word_of_a_check_that_failed() {
    assert_eq!(Dot::of_row(&broken(Agent::Pi)), Dot::Broken);
    assert_eq!(Colour::of(Dot::Broken, false), Colour::Red);
    assert_eq!(Dot::Broken.stand(), Stand::Failed);
    assert!(!Dot::Broken.serves());
}

#[test]
fn the_legend_names_the_red_of_a_program_that_cannot_be_run_and_of_a_setup_that_failed_in_one_entry() {
    let red = |rows: &[Row], failed: &[Agent]| -> Vec<String> {
        plan::legend(rows, failed).into_iter().filter(|entry| entry.colour == Colour::Red).map(|entry| entry.words).collect()
    };
    let only_broken = red(&[broken(Agent::Pi)], &[]);
    assert_eq!(only_broken, [Stand::Failed.word().to_string()]);
    let both = red(&[broken(Agent::Pi), answered(Agent::Claude, Some(true))], &[Agent::Claude]);
    assert_eq!(both.len(), 1, "one entry for one colour");
    assert!(both[0].contains(&Stand::Failed.plain()), "{both:?}");
    assert!(red(&[answered(Agent::Claude, Some(true))], &[]).is_empty(), "no red dot, no entry");
    // An agent whose setup failed and whose program also cannot be run is one red dot, and the setup is what the screen says of it.
    assert_eq!(red(&[broken(Agent::Pi)], &[Agent::Pi]).len(), 1);
}

#[test]
fn the_line_for_a_program_that_cannot_be_run_names_the_agents_that_it_is_about() {
    let one = plan::broken_line_of(&[Agent::Pi]);
    assert!(one.contains(Agent::Pi.title()), "{one}");
    let two = plan::broken_line_of(&[Agent::Pi, Agent::Codex]);
    assert!(two.contains(Agent::Pi.title()) && two.contains(Agent::Codex.title()), "{two}");
}
