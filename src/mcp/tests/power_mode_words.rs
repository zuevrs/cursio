//! The one sentence that the instructions of the tools say of where a Manager's power is read from (build76 w3, backlog b198: the owner's answer "Да: по
//! текущему режиму, а где он неизвестен, по словам запуска"): a helper's power follows its Manager's current mode. It is in the instructions that every
//! client is given when it begins, and not in a tool's description, which may not be longer than 700 bytes (`agent_start` keeps a clause's room under it), and
//! `power_words.rs` counts that each tool says "more power than its Manager has" once.

use super::*;

const SENTENCE: &str = "A worker's power follows its Manager's current mode where its agent's mode is known, and the words the Manager was started with where it is not.";

#[test]
fn the_instructions_say_once_that_a_helpers_power_follows_its_managers_current_mode() {
    let fake = Fake::saying("");
    let server = server_of(&fake);
    let said = server.instructions().split_whitespace().collect::<Vec<_>>().join(" ");
    assert_eq!(said.matches(SENTENCE).count(), 1, "{said}");
    assert!(said.is_ascii(), "{said}");
    // It says no more of what a start gets than the tools do, and no tool grew a second copy of the facts.
    for tool in all_tools(&Options::default()) {
        assert!(!tool.about.contains(SENTENCE), "{}", tool.name);
        assert!(tool.about.len() <= MOST_ABOUT, "{}", tool.name);
    }
}
