//! The examples of the two fields of an agent's page (`examples`): they are the agent's own, never another agent's, and none where Cursio has none of that agent.

use super::examples::{model_example, program_example};
use crate::vendors::VendorId;

fn listed(ids: &[&str]) -> Vec<(String, String)> {
    ids.iter().map(|id| ((*id).to_string(), (*id).to_string())).collect()
}

#[test]
fn the_example_of_a_model_is_one_that_the_agent_itself_listed_and_none_is_made_up() {
    // The first id that has a version in it, spelled as the agent spells it; `auto` and `default` are not examples of an id that a list does not have.
    assert_eq!(model_example(&listed(&["auto", "gemini-2.5-pro", "gemini-2.5-flash"])), Some("gemini-2.5-pro"));
    assert_eq!(model_example(&listed(&["default", "sonnet", "opus"])), None, "no id with a version in it: no example");
    assert_eq!(model_example(&[]), None, "an agent that listed nothing has no example of its own");
}

#[test]
fn the_example_of_a_program_is_the_line_of_the_agents_own_card_and_never_another_agents() {
    for card in VendorId::ALL {
        let spec = card.spec();
        assert_eq!(program_example(spec), spec.default_acp_command.map(str::trim).filter(|line| !line.is_empty()), "{card:?}");
    }
    let lines: Vec<(VendorId, &str)> = VendorId::ALL.into_iter().filter_map(|card| program_example(card.spec()).map(|line| (card, line))).collect();
    for (card, line) in &lines {
        assert!(lines.iter().all(|(other, again)| other == card || again != line), "{card:?}: {line} is another card's line too");
    }
}
