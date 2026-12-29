//! The words of the row `After a restart` of the page of an agent (`agent_page::cursio::restart`) held to the rules of a calm page: a short name and a one-line sentence under it,
//! in English and in Russian, so that a window never has to cut one. What each rule says is a fact of `agent_page/restart_tests.rs`; this is only how it is written.

use super::*;
use crate::agent_page::cursio::{Restart, restart};
use crate::config::Config;
use crate::vendors::VendorId;
use crate::vendors::restart_words::Rule;

const NAME: &str = "After a restart";

/// The row of Claude for each rule, as a config that says the rule would show it.
fn rows() -> Vec<Restart> {
    Rule::ALL.iter().map(|rule| restart(VendorId::Claude, &Config::parse(&format!("[agent_start.claude]\nresume = \"{}\"\n", rule.key())).unwrap()).expect("Claude has the row")).collect()
}

/// The Russian row of an English text, as the window reads it from the table.
fn russian(english: &str) -> Option<String> {
    crate::testkit::tree::read("i18n/ru.tsv")
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .find(|(said, _)| *said == english)
        .map(|(_, rest)| rest.split('\t').next().unwrap_or_default().to_string())
}

#[test]
fn the_name_and_each_sentence_of_the_row_are_calm_in_english() {
    for row in rows() {
        assert_eq!(calm::faults_of(NAME, &row.says), vec![], "{}", row.says);
    }
}

#[test]
fn every_text_of_the_row_has_a_russian_row_and_it_is_calm_too() {
    let name = russian(NAME).expect("the name has a Russian row");
    for row in rows() {
        let said = russian(&row.says).unwrap_or_else(|| panic!("no Russian row for: {}", row.says));
        assert_eq!(calm::faults_of(&name, &said), vec![], "{said}");
        for entry in &row.entries {
            assert!(russian(&entry.shown).is_some(), "no Russian row for: {}", entry.shown);
        }
    }
}
