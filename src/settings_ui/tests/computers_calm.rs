//! What a press on Add makes of what is typed, without a window: the Computers page asks for one field (where ssh goes) and makes the
//! name of the computer from it, unless a name was typed in the field that opens for one. (The page itself is `window_tests/computers_calm.rs`.)

use super::*;
use crate::settings_ui::computers::{machine_to_add, name_from_host};

fn machine(name: &str, host: &str) -> MachineConfig {
    MachineConfig { name: name.into(), host: host.into(), command: None, ssh_args: Vec::new(), watch: false }
}

#[test]
fn a_computer_is_added_from_where_ssh_goes_and_is_named_from_it() {
    for (host, name) in [
        ("me@devbox.example.com", "devbox"),
        ("devbox", "devbox"),
        ("me@mac-mini.local", "mac-mini"),
        ("mini", "mini"),
        ("me@10.0.0.7", "10.0.0.7"),
        ("me@[fe80::1]", "[fe80::1]"),
    ] {
        assert_eq!(name_from_host(host), name, "{host}");
        assert_eq!(machine_to_add("", host, &[]).ok(), Some((name.to_string(), host.to_string())), "{host}");
    }
}

#[test]
fn a_name_that_is_given_is_the_name_and_spaces_round_either_field_do_not_count() {
    assert_eq!(machine_to_add("  my box ", " me@10.0.0.7 ", &[]).ok(), Some(("my box".to_string(), "me@10.0.0.7".to_string())));
}

#[test]
fn what_connect_refuses_it_says_in_one_sentence_and_says_whether_the_name_was_made() {
    let have = [machine("devbox", "me@devbox")];
    // No place to go to: the one thing that is needed.
    let refused = machine_to_add("", "", &have).expect_err("no host");
    assert!(refused.note.starts_with("Say where ssh goes") && !refused.name_made, "{}", refused.note);
    let refused = machine_to_add("my box", "  ", &have).expect_err("a name alone is not enough");
    assert!(refused.note.starts_with("Say where ssh goes"), "{}", refused.note);
    // A name that is made and is taken: the person is shown the name to change.
    let refused = machine_to_add("", "me@devbox.other.example", &have).expect_err("the name devbox is taken");
    assert_eq!(refused.note, "There is one with that name already");
    assert!(refused.name_made, "the made name is what has to change, so the field for it opens");
    // A name that was given and is taken: it is the person's own, and it is not opened for them.
    let refused = machine_to_add("DevBox", "me@other", &have).expect_err("names are not told apart by case");
    assert!(refused.note.contains("with that name already") && !refused.name_made);
    // A place that ssh would read as an option, or that has a space in it.
    for bad in ["-oProxyCommand=x", "me@a b", "bad host"] {
        let refused = machine_to_add("one", bad, &have).err().unwrap_or_else(|| panic!("{bad} is not a place"));
        assert!(refused.note.starts_with("That address is not valid"), "{bad}: {}", refused.note);
    }
    // A user with no host after it is no name at all.
    assert!(machine_to_add("", "me@", &have).is_err());
}

/// A valid address has no limit of length, so a name made of one must have (b903): a 5,000-letter address made a 5,000-letter name, which then
/// stood in the bar's chip, the list of tabs and the config. The name is cut between whole clusters and ends with an ellipsis, and where ssh
/// goes is kept as it was typed.
#[test]
fn a_name_made_of_a_very_long_address_is_cut_and_says_so_and_the_address_stays_whole() {
    use crate::settings_ui::computers::MADE_NAME_MOST;
    let long = format!("me@{}", "a".repeat(5_000));
    let (name, host) = machine_to_add("", &long, &[]).unwrap_or_else(|refused| panic!("a long address is a place: {}", refused.note));
    assert_eq!(host, long, "where ssh goes is never cut");
    assert_eq!(name.chars().count(), MADE_NAME_MOST, "{name}");
    assert_eq!(name, format!("{}\u{2026}", "a".repeat(MADE_NAME_MOST - 1)));
    // An address of numbers is kept whole while it is short, and cut as any other when it is not.
    assert_eq!(name_from_host(&format!("me@{}", "7".repeat(MADE_NAME_MOST))), "7".repeat(MADE_NAME_MOST));
    assert_eq!(name_from_host(&format!("me@{}", "7".repeat(5_000))), format!("{}\u{2026}", "7".repeat(MADE_NAME_MOST - 1)));
    // The longest name that fits is not marked, and one letter more is.
    assert_eq!(name_from_host(&"b".repeat(MADE_NAME_MOST)), "b".repeat(MADE_NAME_MOST));
    assert_eq!(name_from_host(&"b".repeat(MADE_NAME_MOST + 1)), format!("{}\u{2026}", "b".repeat(MADE_NAME_MOST - 1)));
    // A family of emoji is seven `char`s: the cut stands between families, never inside one.
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
    let made = name_from_host(&format!("me@{}", family.repeat(5_000)));
    let kept = made.strip_suffix('\u{2026}').expect("the cut ends with an ellipsis");
    assert!(!kept.is_empty() && kept.chars().count() < MADE_NAME_MOST && kept == family.repeat(kept.chars().count() / 7), "{made}");
    // A name that was given is the person's own as long as a heading can show it; a longer one is cut as a made name is, between whole clusters and
    // with an ellipsis, and where ssh goes is kept as it was typed (b961 decided this on purpose, after b903 had the typed name untouched: the two
    // met at the merge of r197, and this pin is mended to the newer fact).
    let fits = "g".repeat(MADE_NAME_MOST);
    assert_eq!(machine_to_add(&fits, "me@10.0.0.7", &[]).ok(), Some((fits, "me@10.0.0.7".to_string())));
    let given = "g".repeat(MADE_NAME_MOST + 20);
    let cut = format!("{}\u{2026}", "g".repeat(MADE_NAME_MOST - 1));
    assert_eq!(machine_to_add(&given, "me@10.0.0.7", &[]).ok(), Some((cut, "me@10.0.0.7".to_string())));
}
