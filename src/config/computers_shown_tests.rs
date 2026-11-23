//! The computers over ssh that the list of the tabs names (`computers_shown`, `workspace/sidebar_computers.rs`): a key at the top of the config file that a person's own file may carry,
//! read forgivingly. Nothing named, which is what a file that says nothing gives, is every computer; names leave the others out of the list. A key of the wrong kind is left out and
//! nothing else is; what the funnel's menu writes is that one key, in place, and the switch `computers_only_online` beside it is not touched.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn a_file_that_says_nothing_names_no_computer_which_is_every_computer() {
    assert!(Config::parse("").unwrap().computers_shown.is_empty());
    assert!(Config::default().computers_shown.is_empty());
    assert!(Config::parse(TEMPLATE).unwrap().computers_shown.is_empty(), "the template names the key empty");
}

#[test]
fn the_names_are_read_as_they_are_written_and_tidied_as_the_order_of_the_computers_is() {
    let config = Config::parse("computers_shown = [\"studio\", \"lab\"]\n").unwrap();
    assert_eq!(config.computers_shown, ["studio", "lab"]);
    let config = Config::parse("computers_shown = [\" studio \", \"\", \"lab\", \"studio\"]\n").unwrap();
    assert_eq!(config.computers_shown, ["studio", "lab"], "the blanks are cut off, an empty name and a repeat are dropped");
}

#[test]
fn a_key_of_the_wrong_kind_is_left_out_and_every_other_key_is_read() {
    for wrong in ["computers_shown = 3", "computers_shown = \"studio\"", "computers_shown = [1, 2]", "computers_shown = true"] {
        let (config, left_out) = Config::parse_keeping_the_good_keys(&format!("{wrong}\ncomputers_only_online = true\n")).unwrap();
        assert!(config.computers_shown.is_empty(), "{wrong}");
        assert!(config.computers_only_online, "{wrong}: the key beside it is used");
        assert!(!left_out.is_empty() && left_out.iter().all(|one| one.key.starts_with("computers_shown")), "{wrong}: {left_out:?}");
    }
}

#[test]
fn what_the_funnel_writes_is_the_one_key_in_place_and_the_switch_beside_it_is_not_touched() {
    let start = "computers_only_online = true\n";
    let after = apply(start, &Pick::ComputersShown(vec!["studio".into(), "lab".into()]).changes()).unwrap();
    assert!(after.contains("computers_shown = [\"studio\", \"lab\"]"), "{after}");
    assert!(Config::parse(&after).unwrap().computers_only_online, "{after}");
    assert_eq!(Config::parse(&after).unwrap().computers_shown, ["studio", "lab"]);
    // Taken off again, the same key changes in place and nothing is added to the file.
    let again = apply(&after, &Pick::ComputersShown(Vec::new()).changes()).unwrap();
    assert_eq!(again.matches("computers_shown").count(), 1, "{again}");
    assert!(Config::parse(&again).unwrap().computers_shown.is_empty(), "{again}");
    let table = after.lines().position(|line| line.trim_start().starts_with('[')).unwrap_or(usize::MAX);
    let at = after.lines().position(|line| line.trim_start().starts_with("computers_shown")).unwrap();
    assert!(at < table, "a key of the top, not of a table:\n{after}");
}

#[test]
fn the_template_names_the_key_empty_among_the_keys_at_the_top_and_the_reference_says_what_it_does() {
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap_or_else(|| panic!("the template has no line that begins {key}"));
    assert_eq!(TEMPLATE.lines().filter(|line| *line == "# computers_shown = []").count(), 1);
    assert!(at("# computers_only_online") < at("# computers_shown") && at("# computers_shown") < at("# [font]"), "it stands after the switch it holds together with, at the top");
    let row = REFERENCE.lines().find(|line| line.starts_with("| `computers_shown` |")).expect("the table has a row for computers_shown");
    for word in ["`[]`", "every computer", "this Mac is always listed", "`computers_only_online`", "quiet line", "funnel", "`All computers`"] {
        assert!(row.contains(word), "the row of computers_shown in REFERENCE.md does not say {word}");
    }
}
