//! The table of which way an agent that has two is reached by (`[agent_route]`, `config/agent_start.rs`): how a file is read, that ACP is what every agent has when nothing says otherwise, the environment's word
//! that goes before the file's, and the line of a Thread that is put on the other way by the card's own flag.

use super::*;
use crate::vendors::{self, AgentRoute, VendorId};

fn line(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_string()).collect()
}

/// What the environment holds, as a list of the words that a test sets.
fn env<'a>(set: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
    move |name| set.iter().find(|(key, _)| *key == name).map(|(_, value)| (*value).to_string())
}

#[test]
fn a_file_that_says_nothing_reaches_every_agent_by_acp() {
    for config in [Config::default(), Config::parse("").unwrap(), Config::parse(TEMPLATE).unwrap()] {
        assert!(config.agent_route.is_empty(), "the template shows the table and leaves it commented out");
        for card in vendors::all() {
            assert_eq!(config.agent_route_of(card.spec().key), AgentRoute::Acp, "{card:?}");
        }
    }
    assert_eq!(AgentRoute::default(), AgentRoute::Acp, "the route that nothing chose is ACP");
    assert_eq!(agent_start::route_of("dsh", &Config::default(), &env(&[])), AgentRoute::Acp, "dsh is reached by ACP until a word says it is not");
}

#[test]
fn the_file_can_put_dsh_on_its_sdk_and_no_other_agent_with_it() {
    let config = Config::parse("[agent_route]\ndsh = \"sdk\"\n").unwrap();
    assert_eq!(config.agent_route_of("dsh"), AgentRoute::Sdk);
    assert_eq!(config.agent_route_of("claude"), AgentRoute::Acp, "an agent that the file does not name keeps ACP");
    let acp = Config::parse("[agent_route]\ndsh = \"acp\"\n").unwrap();
    assert_eq!(acp.agent_route_of("dsh"), AgentRoute::Acp);
}

#[test]
fn a_card_that_has_one_way_in_has_no_word_here_and_neither_has_a_name_that_is_no_card_s() {
    let config = Config::parse("[agent_route]\nclaude = \"sdk\"\nnobody = \"sdk\"\ndsh = \"sdk\"\n").unwrap();
    assert!(!config.agent_route.contains_key("claude"), "a card that has one way in has nothing to choose: its word is dropped, and the agent is reached as it always was");
    assert!(!config.agent_route.contains_key("nobody"), "so is a word for no card");
    assert_eq!(config.agent_route.keys().map(String::as_str).collect::<Vec<_>>(), ["dsh"]);
    assert_eq!(config.agent_route_of("claude"), AgentRoute::Acp);
}

#[test]
fn a_word_that_names_no_route_is_left_out_with_its_line_and_the_rest_is_kept() {
    let text = "theme = \"dark\"\n\n[agent_route]\ndsh = \"grpc\"\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert!(left_out.iter().any(|left| left.key.contains("agent_route") && left.line == 4), "{left_out:?}");
    assert_eq!(config.agent_route_of("dsh"), AgentRoute::Acp, "a word that is none of the two leaves the agent where it was");
    assert!(Config::parse("[agent_route]\ndsh = 3\n").is_err(), "a number is no route");
}

#[test]
fn the_environment_word_goes_before_the_file_and_a_word_that_is_no_route_is_not_heard() {
    let sdk = Config::parse("[agent_route]\ndsh = \"sdk\"\n").unwrap();
    assert_eq!(agent_start::route_word("dsh"), "CURSIO_ROUTE_DSH");
    assert_eq!(agent_start::route_of("dsh", &sdk, &env(&[])), AgentRoute::Sdk, "the file's word, where the environment has none");
    assert_eq!(agent_start::route_of("dsh", &sdk, &env(&[("CURSIO_ROUTE_DSH", "acp")])), AgentRoute::Acp, "the environment turns it back, for one run");
    assert_eq!(agent_start::route_of("dsh", &Config::default(), &env(&[("CURSIO_ROUTE_DSH", " SDK ")])), AgentRoute::Sdk, "a word is read trimmed and in any case");
    assert_eq!(agent_start::route_of("dsh", &sdk, &env(&[("CURSIO_ROUTE_DSH", "grpc")])), AgentRoute::Sdk, "a word that names no route is as if it were not there");
    assert_eq!(agent_start::route_of("dsh", &Config::default(), &env(&[("CURSIO_ROUTE_CLAUDE", "sdk")])), AgentRoute::Acp, "the word of another agent is none of dsh's");
}

#[test]
fn a_line_of_dsh_is_put_on_the_route_by_the_card_s_own_flag_and_back() {
    let card = VendorId::Dsh.spec().acp_quirks.sdk_route().expect("dsh has a second way in");
    let acp = line(&["dsh", "--profile", "acp"]);
    let sdk = line(&["dsh", "--profile", "sdk"]);
    assert_eq!(card.put_on(&acp, AgentRoute::Sdk), sdk);
    assert_eq!(card.put_on(&sdk, AgentRoute::Acp), acp);
    assert!(card.is_on(&sdk) && !card.is_on(&acp));
    assert_eq!(card.put_on(&sdk, AgentRoute::Sdk), sdk, "a line that is on the route stays");
    let joined = line(&["dsh", "--profile=acp"]);
    assert_eq!(card.put_on(&joined, AgentRoute::Sdk), line(&["dsh", "--profile=sdk"]), "the flag joined to its value is read too");
    let own = line(&["dsh", "--profile", "work"]);
    assert_eq!(card.put_on(&own, AgentRoute::Sdk), own, "a profile of the person's own is not the card's to rename");
    let none = line(&["dsh"]);
    assert_eq!(card.put_on(&none, AgentRoute::Sdk), none, "a line with no profile is left as it was");
}

#[test]
fn the_route_of_a_line_of_an_agent_that_has_one_way_in_is_acp() {
    // Neither the file of this computer nor its environment is read: the question is answered by the card alone.
    let claude = line(&["claude-agent-acp"]);
    assert_eq!(agent_start::route_for_line(&claude), AgentRoute::Acp);
    let nothing = line(&["no-such-agent"]);
    assert_eq!(agent_start::route_for_line(&nothing), AgentRoute::Acp);
}
