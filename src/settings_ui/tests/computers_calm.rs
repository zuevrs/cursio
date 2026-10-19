//! What a press on Connect makes of what is typed, without a window: the Computers page asks for one field (where ssh goes) and makes the
//! name of the computer from it, unless the name was given behind `Name it`. (The page itself is `window_tests/computers_calm.rs`.)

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
    let refused = machine_to_add("", "", &have).err().expect("no host");
    assert!(refused.note.starts_with("Say where ssh goes") && !refused.name_made, "{}", refused.note);
    let refused = machine_to_add("my box", "  ", &have).err().expect("a name alone is not enough");
    assert!(refused.note.starts_with("Say where ssh goes"), "{}", refused.note);
    // A name that is made and is taken: the person is shown the name to change.
    let refused = machine_to_add("", "me@devbox.other.example", &have).err().expect("the name devbox is taken");
    assert_eq!(refused.note, "There is one with that name already");
    assert!(refused.name_made, "the made name is what has to change, so the field for it opens");
    // A name that was given and is taken: it is the person's own, and it is not opened for them.
    let refused = machine_to_add("DevBox", "me@other", &have).err().expect("names are not told apart by case");
    assert!(refused.note.contains("with that name already") && !refused.name_made);
    // A place that ssh would read as an option, or that has a space in it.
    for bad in ["-oProxyCommand=x", "me@a b", "bad host"] {
        let refused = machine_to_add("one", bad, &have).err().unwrap_or_else(|| panic!("{bad} is not a place"));
        assert!(refused.note.starts_with("That address is not valid"), "{bad}: {}", refused.note);
    }
    // A user with no host after it is no name at all.
    assert!(machine_to_add("", "me@", &have).is_err());
}
