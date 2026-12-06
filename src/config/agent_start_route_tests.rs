//! The road that a Thread of pi takes (`[agent_start.pi] route`, `config/agent_start.rs`): which words a file may say, what becomes of a word that names no road, and that no other agent
//! has one. The road itself is `vendors::pi::Route`; here is only the setting that picks it.

use super::*;
use crate::vendors::{VendorId, pi};

fn pi_table(route: &str) -> String {
    format!("[agent_start.pi]\nroute = {route}\n")
}

#[test]
fn a_file_that_names_a_road_for_pi_is_read_in_the_cards_own_word() {
    for (written, kept) in [("rpc", "rpc"), ("acp", "acp"), ("RPC", "rpc"), (" Acp ", "acp")] {
        let config = Config::parse(&pi_table(&format!("{written:?}"))).unwrap();
        assert_eq!(config.pi_route_setting(), Some(kept), "{written:?}");
        let table = config.agent_start_of(VendorId::Pi).expect("the table of pi is kept: a road alone is something");
        assert!(!table.is_empty() && !table.has_words(), "a road is no word of the start line, so the line of a start is the line of today: {table:?}");
        assert_eq!(pi::route_chosen(None, config.pi_route_setting()).key(), kept);
    }
}

#[test]
fn a_word_that_names_no_road_is_not_heard_and_the_table_it_stood_in_goes_with_it() {
    for bad in ["\"fast\"", "\"\"", "\"rpc2\"", "\"acp rpc\""] {
        let config = Config::parse(&pi_table(bad)).unwrap();
        assert_eq!(config.pi_route_setting(), None, "{bad}");
        assert_eq!(config.agent_start_of(VendorId::Pi), None, "{bad}: a table with nothing in it is dropped");
        assert_eq!(pi::route_chosen(None, config.pi_route_setting()), pi::DEFAULT_ROUTE, "{bad}: the Thread takes the card's own road");
    }
    // A value of the wrong kind is left out with its place, as every other key of the table is, and the good keys of the file stay.
    let (config, left_out) = Config::parse_keeping_the_good_keys("[agent_start.pi]\nroute = 7\nmodel = \"glm-5.3-flash\"\n").unwrap();
    assert_eq!(config.pi_route_setting(), None);
    assert_eq!(config.agent_start_of(VendorId::Pi).and_then(|table| table.model.as_deref()), Some("glm-5.3-flash"));
    assert!(!left_out.is_empty(), "the wrong value is told");
}

#[test]
fn the_road_is_pis_alone_and_the_words_next_to_it_are_kept_as_they_were() {
    let config = Config::parse("[agent_start.claude]\nroute = \"rpc\"\nmodel = \"opus\"\n\n[agent_start.codex]\nroute = \"rpc\"\n\n[agent_start.pi]\nroute = \"rpc\"\nmodel = \"glm-5.3-flash\"\neffort = \"high\"\n").unwrap();
    assert_eq!(config.pi_route_setting(), Some("rpc"));
    assert_eq!(config.agent_start_of(VendorId::Codex), None, "a road named for an agent that has one road says nothing, and its table with it");
    let claude = config.agent_start_of(VendorId::Claude).expect("Claude Code's own words stay");
    assert_eq!((claude.route.as_deref(), claude.model.as_deref()), (None, Some("opus")));
    let pi = config.agent_start_of(VendorId::Pi).expect("pi's table");
    assert_eq!((pi.model.as_deref(), pi.effort.as_deref(), pi.route.as_deref()), (Some("glm-5.3-flash"), Some("high"), Some("rpc")));
    assert_eq!(pi.word(StartWord::Model).as_deref(), Some("glm-5.3-flash"), "the four words of the table are still the four");
}

#[test]
fn a_file_that_says_nothing_of_a_road_leaves_pi_on_the_card_s_own() {
    for config in [Config::default(), Config::parse("").unwrap(), Config::parse("[agent_start.pi]\nmodel = \"glm-5.3-flash\"\n").unwrap()] {
        assert_eq!(config.pi_route_setting(), None);
        assert_eq!(pi::route_chosen(None, config.pi_route_setting()), pi::Route::Acp);
    }
}
