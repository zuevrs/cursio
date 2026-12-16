//! `cursio mcp status` lists every agent and takes no name: a name after it is said, and is not taken for the one agent that was asked about while all are listed.

use super::*;

fn given(items: &[&str]) -> Result<(), String> {
    status_options_ok(&items.iter().map(|item| item.to_string()).collect::<Vec<_>>())
}

#[test]
fn a_name_after_status_is_said_and_nothing_is_listed_for_it() {
    assert!(given(&[]).is_ok());
    let said = given(&["claude"]).unwrap_err();
    assert!(said.starts_with("cursio mcp status:") && said.contains("claude"), "{said}");
    assert!(given(&["--", "claude"]).is_err(), "what follows the two dashes is a word, not a way round");
}

#[test]
fn an_option_is_still_said_as_an_option() {
    let said = given(&["--json"]).unwrap_err();
    assert!(said.contains("--json") && said.contains("not an option"), "{said}");
}
