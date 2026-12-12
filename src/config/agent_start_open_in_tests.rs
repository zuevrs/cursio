//! Where each agent opens when a door names no form (`[agent_start.NAME] open_in`, `OpenIn`): how a file says it, which words are heard, and how the page of an agent in Settings writes it and takes
//! it out. Which doors read it, and what they make of it with the older lists, is `agents::opens_in`'s (`agents/opens_in_tests.rs`).

use super::*;
use crate::config_edit::{Pick, apply};
use crate::testkit::small::lines_of;
use crate::vendors::{self, VendorId};

#[test]
fn a_file_with_no_word_says_nothing_of_where_any_agent_opens() {
    for config in [Config::default(), Config::parse("").unwrap(), Config::parse(TEMPLATE).unwrap()] {
        for card in vendors::all() {
            assert_eq!(config.open_in_of(*card), None, "{card:?}");
        }
    }
}

#[test]
fn the_word_is_read_by_the_key_of_the_card_in_any_case_and_a_word_that_is_neither_choice_is_not_kept() {
    let file = "[agent_start.claude]\nopen_in = \"terminal\"\n\n[agent_start.codex]\nopen_in = \" Thread \"\n\n[agent_start.omp]\nopen_in = \"both\"\n";
    let config = Config::parse(file).unwrap();
    assert_eq!(config.open_in_of(VendorId::Claude), Some(OpenIn::Terminal));
    assert_eq!(config.open_in_of(VendorId::Codex), Some(OpenIn::Thread));
    assert_eq!(config.open_in_of(VendorId::Omp), None, "a word that names neither is not heard");
    assert_eq!(config.agent_start_of(VendorId::Omp), None, "and a table that holds nothing else is dropped");
}

#[test]
fn the_choice_is_no_word_of_a_start_line_and_a_table_that_holds_only_it_is_kept() {
    let config = Config::parse("[agent_start.claude]\nopen_in = \"terminal\"\nmodel = \"opus\"\n").unwrap();
    let table = config.agent_start_of(VendorId::Claude).expect("a table for Claude Code");
    assert_eq!((table.model.as_deref(), table.effort.as_deref(), table.mode.as_deref()), (Some("opus"), None, None));
    assert_eq!(table.word(StartWord::Model).as_deref(), Some("opus"));
    let alone = Config::parse("[agent_start.claude]\nopen_in = \"terminal\"\n").unwrap();
    let table = alone.agent_start_of(VendorId::Claude).expect("the choice alone is a table");
    assert!(!table.has_words(), "no word of a start line is in it");
    assert!(!table.is_empty());
}

#[test]
fn the_page_of_an_agent_writes_the_choice_of_the_terminal_and_takes_it_out_for_the_thread() {
    let terminal = Pick::AcpAgent("Claude Code".to_string(), false).changes();
    let thread = Pick::AcpAgent("Claude Code".to_string(), true).changes();
    let written = apply("", &terminal).unwrap();
    assert_eq!(lines_of(&written, "open_in"), 1, "one line for the choice:\n{written}");
    assert_eq!(Config::parse(&written).unwrap().open_in_of(VendorId::Claude), Some(OpenIn::Terminal));
    let again = apply(&written, &terminal).unwrap();
    assert_eq!(lines_of(&again, "open_in"), 1, "the same key is written in place:\n{again}");
    let back = apply(&written, &thread).unwrap();
    assert_eq!(Config::parse(&back).unwrap().open_in_of(VendorId::Claude), None, "the Thread is what nothing says:\n{back}");
    assert!(!back.contains("agent_start"), "and the table that held only the choice is gone with it:\n{back}");
}

#[test]
fn the_choice_leaves_the_other_words_of_the_table_and_the_other_agents_as_they_were() {
    let start = "[agent_start.claude]\nmodel = \"opus\"\n\n[agent_start.codex]\nopen_in = \"terminal\"\n";
    let terminal = apply(start, &Pick::AcpAgent("Claude Code".to_string(), false).changes()).unwrap();
    let config = Config::parse(&terminal).unwrap();
    assert_eq!(config.open_in_of(VendorId::Claude), Some(OpenIn::Terminal));
    assert_eq!(config.open_in_of(VendorId::Codex), Some(OpenIn::Terminal), "Codex was not asked");
    let back = apply(&terminal, &Pick::AcpAgent("Claude Code".to_string(), true).changes()).unwrap();
    let config = Config::parse(&back).unwrap();
    assert_eq!(config.open_in_of(VendorId::Claude), None);
    assert_eq!(config.agent_start_of(VendorId::Claude).and_then(|table| table.model.as_deref()), Some("opus"), "the model of the table is kept");
    assert_eq!(config.open_in_of(VendorId::Codex), Some(OpenIn::Terminal));
}

#[test]
fn an_agent_that_no_card_knows_has_no_place_for_the_choice_and_only_the_older_lists_say_it() {
    let written = apply("", &Pick::AcpAgent("My Own Agent".to_string(), false).changes()).unwrap();
    assert!(!written.contains("open_in"), "no table is made for a name that is no card's:\n{written}");
}
