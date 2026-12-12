//! An agent whose program is here and cannot be run: it is not "no agent found", it is not signed out, and it is not served; it has its own dot, its own line (the reason, under the marks) and a place in the legend.

use super::plan::{self, Colour, Dot};
use super::stand::Stand;
use super::{Agent, Standing};
use crate::firstrun::{Probe, Row};

fn row(agent: Agent, here: bool, probe: Probe) -> Row {
    Row { agent, here, program: None, probe, hooks: Standing::Done }
}

fn broken(agent: Agent) -> Row {
    row(agent, true, Probe::Broken(WHY.into()))
}

fn answered(agent: Agent, signed_in: Option<bool>) -> Row {
    row(agent, true, Probe::Answered { version: Some("1.0".into()), signed_in })
}

/// What a program that cannot be run says when it is asked: the reason that the screen shows.
const WHY: &str = "it ended with exit code 127";

/// Mended to the new fact: the reason used to stand under the marks only on a screen where nothing else had the place (`Readiness::broken_only`) and was a tooltip otherwise; it is a line
/// under the marks in every state now, so a program that cannot be run beside a ready agent, or beside one that has to sign in, says why as well.
#[test]
fn a_program_that_cannot_be_run_is_found_and_is_not_served_and_says_why_whatever_stands_beside_it() {
    let rows = [broken(Agent::Pi), row(Agent::Claude, false, Probe::Pending)];
    let alone = plan::readiness(&rows);
    assert!(!alone.none_found(), "it is here: the line that says that none was found would be false of it");
    assert!(!alone.serves());
    assert_eq!(alone.sign_in_only(), None);
    assert_eq!(plan::cannot_run(&rows), [(vec![Agent::Pi], WHY.to_string())]);
    assert_eq!(plan::served(&[broken(Agent::Pi)]), Vec::<Agent>::new(), "Continue writes nothing for a program that does not run");
    assert!(plan::plan(&[broken(Agent::Pi)], true).agents().is_empty());

    let with_a_ready_one = [broken(Agent::Pi), answered(Agent::Claude, Some(true))];
    assert!(plan::readiness(&with_a_ready_one).serves());
    assert_eq!(plan::cannot_run(&with_a_ready_one), [(vec![Agent::Pi], WHY.to_string())], "the switch has the place and the reason is under the marks all the same");

    let with_one_to_sign_in = [broken(Agent::Pi), answered(Agent::Codex, Some(false))];
    assert_eq!(plan::readiness(&with_one_to_sign_in).sign_in_only(), Some(&[Agent::Codex][..]), "the line of the sign-in has the place");
    assert_eq!(plan::cannot_run(&with_one_to_sign_in), [(vec![Agent::Pi], WHY.to_string())]);

    assert!(plan::readiness(&[row(Agent::Pi, false, Probe::Pending)]).none_found(), "an agent that is not here is not found");
    assert!(plan::cannot_run(&[row(Agent::Pi, false, Probe::Pending), answered(Agent::Claude, Some(true))]).is_empty(), "nothing cannot be run: nothing is said");
}

#[test]
fn programs_that_cannot_be_run_for_one_reason_are_one_line_and_every_other_reason_is_its_own() {
    let rows = [
        broken(Agent::Pi),
        row(Agent::Codex, true, Probe::Broken("it ended with exit code 126".into())),
        broken(Agent::Gemini),
        answered(Agent::Claude, Some(true)),
        row(Agent::Cursor, false, Probe::Pending),
    ];
    assert_eq!(
        plan::cannot_run(&rows),
        [(vec![Agent::Pi, Agent::Gemini], WHY.to_string()), (vec![Agent::Codex], "it ended with exit code 126".to_string())],
        "in the order each reason first came, with the agents it is the reason of"
    );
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

/// Mended to the new fact: the line said that the program could not be run and sent a person to a tooltip for the reason; it names the agents and says the reason itself.
#[test]
fn the_line_for_a_program_that_cannot_be_run_names_the_agents_that_it_is_about_and_says_why() {
    let one = plan::cannot_run_line(&[Agent::Pi], WHY);
    assert!(one.contains(Agent::Pi.title()) && one.ends_with(WHY), "{one}");
    let two = plan::cannot_run_line(&[Agent::Pi, Agent::Codex], WHY);
    assert!(two.contains(Agent::Pi.title()) && two.contains(Agent::Codex.title()) && two.ends_with(WHY), "{two}");
}
