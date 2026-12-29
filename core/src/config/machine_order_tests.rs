//! The order of the Computers (`machine_order`, `crate::machine_order`): a key of the config file that a person's own file may carry, read forgivingly. The
//! `[[machine]]` tables are read in the order the key names them, a name that no computer has is passed over, and a computer that the key does not name stands
//! after the ones it names, in the order it was written in. A key of the wrong kind is left out and nothing else is; what Settings writes is that one key and
//! no line of the tables moves.

use super::*;
use crate::config_edit::{Pick, apply};

const THREE: &str = "[[machine]]\nname = \"alpha\"\nhost = \"me@alpha\"\n\n[[machine]]\nname = \"beta\"\nhost = \"me@beta\"\n\n[[machine]]\nname = \"gamma\"\nhost = \"me@gamma\"\n";

fn names(config: &Config) -> Vec<&str> {
    config.machines.iter().map(|machine| machine.name.as_str()).collect()
}

#[test]
fn a_file_with_no_order_reads_the_computers_in_the_order_they_are_written() {
    let config = Config::parse(THREE).unwrap();
    assert!(config.machine_order.is_empty());
    assert_eq!(names(&config), ["alpha", "beta", "gamma"]);
    assert!(Config::default().machine_order.is_empty());
}

#[test]
fn the_computers_stand_in_the_order_the_key_names_them_and_the_one_it_does_not_name_goes_last() {
    let config = Config::parse(&format!("machine_order = [\"gamma\", \"alpha\"]\n{THREE}")).unwrap();
    assert_eq!(config.machine_order, ["gamma", "alpha"]);
    assert_eq!(names(&config), ["gamma", "alpha", "beta"]);
    // The command line asks for a computer by name and gets the same one, whatever the order.
    assert_eq!(config.machine("beta").map(|machine| machine.host.as_str()), Some("me@beta"));
}

#[test]
fn a_name_that_no_computer_has_a_name_twice_and_blanks_round_a_name_are_read_forgivingly() {
    let text = format!("machine_order = [\" beta \", \"gone\", \"\", \"beta\", \"gamma\"]\n{THREE}");
    let config = Config::parse(&text).unwrap();
    assert_eq!(config.machine_order, ["beta", "gone", "gamma"], "the blanks are cut off, an empty name and a repeat are dropped");
    assert_eq!(names(&config), ["beta", "gamma", "alpha"], "a name that no computer has is passed over");
}

#[test]
fn a_key_of_the_wrong_kind_is_left_out_and_every_other_key_is_read() {
    for wrong in ["machine_order = 3", "machine_order = \"gamma\"", "machine_order = [1, 2]"] {
        let (config, left_out) = Config::parse_keeping_the_good_keys(&format!("{wrong}\nchat_tools = \"all\"\n{THREE}")).unwrap();
        assert!(config.machine_order.is_empty(), "{wrong}");
        assert_eq!(names(&config), ["alpha", "beta", "gamma"], "{wrong}");
        assert_eq!(config.chat_tools, Some(ChatTools::All), "{wrong}");
        assert!(!left_out.is_empty() && left_out.iter().all(|one| one.key.starts_with("machine_order")), "{wrong}: {left_out:?}");
    }
}

#[test]
fn what_settings_writes_is_the_one_key_and_the_tables_stay_as_they_were() {
    let changes = Pick::MachineOrder(vec!["gamma".into(), "alpha".into(), "beta".into()]).changes();
    let after = apply(THREE, &changes).unwrap();
    assert!(after.contains("machine_order = [\"gamma\", \"alpha\", \"beta\"]"), "{after}");
    assert!(after.contains(THREE.trim_end()), "no line of a table moved: {after}");
    assert_eq!(names(&Config::parse(&after).unwrap()), ["gamma", "alpha", "beta"]);
    // Put in another order, the same key changes in place and nothing is added to the file.
    let again = apply(&after, &Pick::MachineOrder(vec!["beta".into(), "gamma".into(), "alpha".into()]).changes()).unwrap();
    assert_eq!(again.matches("machine_order").count(), 1, "{again}");
    assert_eq!(names(&Config::parse(&again).unwrap()), ["beta", "gamma", "alpha"]);
    // A computer added later is the last, and one that is taken off leaves the others in their order.
    let added = apply(&again, &Pick::AddMachine { name: "delta".into(), host: "me@delta".into() }.changes()).unwrap();
    assert_eq!(names(&Config::parse(&added).unwrap()), ["beta", "gamma", "alpha", "delta"]);
    let forgotten = apply(&added, &Pick::ForgetMachine("gamma".into()).changes()).unwrap();
    assert_eq!(names(&Config::parse(&forgotten).unwrap()), ["beta", "alpha", "delta"]);
}
