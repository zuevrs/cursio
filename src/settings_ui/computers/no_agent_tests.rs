//! When a computer is said to have no agent: every agent that was looked for is absent there, and a look that named none says nothing of it.

use super::*;

fn entry(word: &str, standing: welcome::Standing) -> welcome::Entry {
    welcome::Entry { agent: welcome::Agent::of_program(word).expect("it is a card"), standing, place: String::new() }
}

#[test]
fn a_computer_has_no_agent_only_where_every_one_looked_for_is_absent() {
    use welcome::Standing::{Absent, Done, Open};
    assert!(!has_no_agent(&[]), "a look that named nothing says nothing of the computer");
    assert!(has_no_agent(&[entry("claude", Absent), entry("codex", Absent)]));
    assert!(!has_no_agent(&[entry("claude", Absent), entry("codex", Open)]), "one that is there and not set up is there");
    assert!(!has_no_agent(&[entry("claude", Done)]));
}

#[test]
fn the_line_of_a_computer_with_no_agent_names_the_computer() {
    assert!(no_agent_there("build box").contains("build box"));
}
