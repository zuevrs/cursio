//! What the row `After a restart` of the page of one agent offers (`agent_page::cursio::restart`): the three rules in the order that a pick goes back to them, the one that stands, and a
//! line under the row for each. No window and no file of a person's own: a config is read from text.

use super::cursio::{Restart, restart};
use crate::config::Config;
use crate::vendors::restart_words::Rule;
use crate::testkit::vendors::{all, with_tenth};
use crate::vendors::VendorId;

fn row(text: &str, card: VendorId) -> Restart {
    let config = Config::parse(text).unwrap();
    restart(card, &config).expect("the card has words that a restart decides about")
}

fn standing(row: &Restart) -> Rule {
    row.entries[row.lit].rule
}

#[test]
fn the_three_rules_are_offered_in_the_order_that_a_pick_goes_back_to_them_and_the_usual_one_stands_when_nothing_is_said() {
    let row = row("", VendorId::Claude);
    let rules: Vec<Rule> = row.entries.iter().map(|entry| entry.rule).collect();
    assert_eq!(rules, Rule::ALL);
    assert_eq!(standing(&row), Rule::Safe);
}

#[test]
fn the_rule_that_the_person_said_for_an_agent_stands_for_that_agent_alone() {
    let text = "[agent_start.claude]\nresume = \"plain\"\n\n[agent_start.codex]\nresume = \"same\"\n";
    assert_eq!(standing(&row(text, VendorId::Claude)), Rule::Plain);
    assert_eq!(standing(&row(text, VendorId::Codex)), Rule::Same);
    assert_eq!(standing(&row(text, VendorId::Omp)), Rule::Safe);
    // A word that is none of the three is not heard: the row shows what the restart will do.
    assert_eq!(standing(&row("[agent_start.claude]\nresume = \"always\"\n", VendorId::Claude)), Rule::Safe);
}

#[test]
fn each_rule_has_a_line_of_its_own_under_the_row() {
    let lines: Vec<String> = Rule::ALL.iter().map(|rule| row(&format!("[agent_start.claude]\nresume = \"{}\"\n", rule.key()), VendorId::Claude).says).collect();
    for (at, line) in lines.iter().enumerate() {
        assert!(!line.is_empty(), "{:?} says nothing", Rule::ALL[at]);
        assert!(lines[..at].iter().all(|other| other != line), "two rules say the same: {line}");
    }
}

#[test]
fn every_card_that_has_words_has_the_row_and_a_card_with_none_has_none() {
    let config = Config::default();
    for card in all() {
        let spec = card.spec();
        assert_eq!(restart(*card, &config).is_some(), !spec.restart_words.is_empty(), "{}", spec.key);
    }
    assert!(with_tenth(|| restart(VendorId::Tenth, &config)).is_none(), "a card with no words has nothing for the rules to decide");
}
