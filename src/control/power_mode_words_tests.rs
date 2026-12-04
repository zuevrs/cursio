//! The one sentence that the help of `cursio agent start` says of where a Manager's power is read from (build76 w3, backlog b198: the owner's answer
//! "Да: по текущему режиму, а где он неизвестен, по словам запуска"): a helper's power follows its Manager's current mode. The rest of what the help says of
//! the cap is pinned by `helper_power_tests.rs`, and the sentence must not say "more power than its Manager has" a second time (that pin counts it).

use super::*;

const SENTENCE: &str = "A worker's power follows its Manager's current mode where its agent's mode is known, and the words the Manager was started with where it is not";

/// The help as one line of single spaces.
fn help() -> String {
    USAGE.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn the_help_of_agent_start_says_that_a_helpers_power_follows_its_managers_current_mode() {
    let help = help();
    let start = help.find("cursio agent start").expect("the help has an entry for agent start");
    let end = help[start..].find(" cursio agent prompt").map_or(help.len(), |at| start + at);
    let entry = &help[start..end];
    assert!(entry.contains(SENTENCE), "{entry}");
    // Once, in the one place a person or an agent reads of the start; the other commands that start an agent say what they said.
    assert_eq!(help.matches(SENTENCE).count(), 1);
    assert!(!SENTENCE.contains("more power than its Manager has"));
    assert!(USAGE.is_ascii());
}
