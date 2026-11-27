//! The computers over ssh that were disconnected (`computers_disconnected`, `machines/presence.rs`, b4147): a key at the top of the config file, read forgivingly. Their entries stay in the file
//! and the window holds nothing of them. Nothing named, which is what a file that says nothing gives, is every computer as it was; a key of the wrong kind is left out and nothing else is;
//! what Settings, the list of the tabs and the palette write is that one key, in place; and a computer that is taken off the list, or called by another name, takes its place in the key with it.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

const TWO: &str = "computers_disconnected = [\"studio\", \"lab\"]\n\n[[machine]]\nname = \"studio\"\nhost = \"me@studio.example\"\n\n[[machine]]\nname = \"lab\"\nhost = \"me@lab.example\"\n";

#[test]
fn a_file_that_says_nothing_disconnects_no_computer() {
    assert!(Config::parse("").unwrap().computers_disconnected.is_empty());
    assert!(Config::default().computers_disconnected.is_empty());
    assert!(Config::parse(TEMPLATE).unwrap().computers_disconnected.is_empty(), "the template names the key empty");
}

#[test]
fn the_names_are_read_as_they_are_written_and_tidied_as_the_order_of_the_computers_is() {
    let config = Config::parse("computers_disconnected = [\"studio\", \"lab\"]\n").unwrap();
    assert_eq!(config.computers_disconnected, ["studio", "lab"]);
    let config = Config::parse("computers_disconnected = [\" studio \", \"\", \"lab\", \"studio\"]\n").unwrap();
    assert_eq!(config.computers_disconnected, ["studio", "lab"], "the blanks are cut off, an empty name and a repeat are dropped");
}

#[test]
fn a_key_of_the_wrong_kind_is_left_out_and_every_other_key_is_read() {
    for wrong in ["computers_disconnected = 3", "computers_disconnected = \"studio\"", "computers_disconnected = [1, 2]", "computers_disconnected = true"] {
        let (config, left_out) = Config::parse_keeping_the_good_keys(&format!("{wrong}\ncomputers_only_online = true\n")).unwrap();
        assert!(config.computers_disconnected.is_empty(), "{wrong}");
        assert!(config.computers_only_online, "{wrong}: the key beside it is used");
        assert!(!left_out.is_empty() && left_out.iter().all(|one| one.key.starts_with("computers_disconnected")), "{wrong}: {left_out:?}");
    }
}

#[test]
fn a_disconnected_computer_keeps_its_entry_in_the_file() {
    let config = Config::parse(TWO).unwrap();
    assert_eq!(config.computers_disconnected, ["studio", "lab"]);
    assert_eq!(config.machines.iter().map(|machine| machine.name.as_str()).collect::<Vec<_>>(), ["studio", "lab"], "both entries are read, with their hosts");
    assert_eq!(config.machines[0].host, "me@studio.example");
}

#[test]
fn what_is_written_is_the_one_key_in_place_and_the_list_reads_back_as_it_was_written() {
    let start = "computers_only_online = true\n\n[[machine]]\nname = \"studio\"\nhost = \"me@studio.example\"\n";
    let after = apply(start, &Pick::ComputersDisconnected(vec!["studio".into(), "lab".into()]).changes()).unwrap();
    assert!(after.contains("computers_disconnected = [\"studio\", \"lab\"]"), "{after}");
    let config = Config::parse(&after).unwrap();
    assert_eq!(config.computers_disconnected, ["studio", "lab"]);
    assert!(config.computers_only_online, "the switch beside it is not touched:\n{after}");
    assert_eq!(config.machines.len(), 1, "the entry of the computer is not touched:\n{after}");
    // Connected again, the same key changes in place and nothing is added to the file.
    let again = apply(&after, &Pick::ComputersDisconnected(Vec::new()).changes()).unwrap();
    assert_eq!(again.matches("computers_disconnected").count(), 1, "{again}");
    assert!(Config::parse(&again).unwrap().computers_disconnected.is_empty(), "{again}");
    let table = after.lines().position(|line| line.trim_start().starts_with('[')).unwrap_or(usize::MAX);
    let at = after.lines().position(|line| line.trim_start().starts_with("computers_disconnected")).unwrap();
    assert!(at < table, "a key of the top, not of a table:\n{after}");
}

#[test]
fn a_computer_that_is_taken_off_the_list_is_taken_out_of_the_key_so_that_one_added_under_its_name_is_not_born_disconnected() {
    let gone = apply(TWO, &Pick::ForgetMachine("studio".into()).changes()).unwrap();
    let config = Config::parse(&gone).unwrap();
    assert_eq!(config.computers_disconnected, ["lab"], "{gone}");
    assert_eq!(config.machines.len(), 1, "{gone}");
    let added = apply(&gone, &Pick::AddMachine { name: "studio".into(), host: "me@studio.example".into() }.changes()).unwrap();
    let config = Config::parse(&added).unwrap();
    assert_eq!(config.machines.len(), 2);
    assert_eq!(config.computers_disconnected, ["lab"], "the new studio is connected:\n{added}");
    assert_eq!(apply(TWO, &Pick::ForgetMachine("nothing".into()).changes()).unwrap(), TWO, "a name that no computer has changes nothing");
}

#[test]
fn a_computer_that_is_called_by_another_name_is_called_so_in_the_key() {
    let renamed = apply(TWO, &Pick::RenameMachine { from: "lab".into(), to: "bench".into() }.changes()).unwrap();
    let config = Config::parse(&renamed).unwrap();
    assert_eq!(config.computers_disconnected, ["studio", "bench"], "{renamed}");
    assert_eq!(config.machines.iter().map(|machine| machine.name.as_str()).collect::<Vec<_>>(), ["studio", "bench"]);
}

#[test]
fn the_template_names_the_key_empty_among_the_keys_at_the_top_and_the_reference_says_what_it_does() {
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap_or_else(|| panic!("the template has no line that begins {key}"));
    assert_eq!(TEMPLATE.lines().filter(|line| *line == "# computers_disconnected = []").count(), 1);
    assert!(at("# computers_shown") < at("# computers_disconnected") && at("# computers_disconnected") < at("# [font]"), "it stands after the key it is read beside, at the top");
    let row = REFERENCE.lines().find(|line| line.starts_with("| `computers_disconnected` |")).expect("the table has a row for computers_disconnected");
    for word in ["`[]`", "entry stays", "carries on", "not opened", "`Disconnected`", "`Connect`", "Settings, Computers", "palette"] {
        assert!(row.contains(word), "the row of computers_disconnected in REFERENCE.md does not say {word}");
    }
}
