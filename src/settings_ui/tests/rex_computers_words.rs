//! What the form that adds a computer says when it refuses (`build134_rex_small_words`, the address-field rows of Rex's 40 small things):
//! a sentence that names the forms that work and not only that the address is `not valid`, and an address that was added already is
//! refused with the name of the computer that has it. Each sentence is tried on what a hostile hand types: an empty field, 5,000
//! characters, emoji and a trailing space.

use super::*;
use crate::settings_ui::computers::{ADDRESS_MISSING, ADDRESS_NOT_VALID, NAME_TAKEN, address_taken, machine_to_add};

fn machine(name: &str, host: &str) -> MachineConfig {
    MachineConfig { name: name.into(), host: host.into(), command: None, ssh_args: Vec::new(), watch: false }
}

/// The most letters that the row under the address box holds at 640 points (it is one line tall): this keeps a sentence from growing
/// past it where no window is made; `window_tests/computers_words.rs` measures the real width.
const ONE_LINE: usize = 66;

/// A family of emoji: seven `char`s joined, one cluster.
const FAMILY: &str = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";

#[test]
fn the_refusals_of_the_address_name_the_forms_that_work_and_are_one_line() {
    for note in [ADDRESS_MISSING, ADDRESS_NOT_VALID] {
        assert!(note.contains("user@host") && note.contains("ssh config"), "a refusal that names no form is only `invalid`: {note}");
        assert!(note.chars().count() <= ONE_LINE, "{note}");
    }
    // The forms are the ones that the box's own hint names and that `is_place` takes: a hint and a refusal that named two different
    // things would send a person round in a circle.
    let hint = page_words::MACHINE_HOST_HINT;
    assert!(hint.contains("user@host") && hint.contains("ssh config"), "{hint}");
    assert!(crate::remote::is_place("me@devbox") && crate::remote::is_place("devbox"));
}

#[test]
fn a_wrong_address_gets_the_same_sentence_whatever_the_hand_typed() {
    let have = [machine("devbox", "me@devbox")];
    let huge = format!("me@{} x", "h".repeat(5_000));
    let emoji = format!("{FAMILY} {FAMILY}");
    for name in ["one", ""] {
        for typed in ["-oProxyCommand=x", "me@a b", "bad host", " me@a b ", "me@a b\t", huge.as_str(), emoji.as_str(), "\u{7}"] {
            let refused = machine_to_add(name, typed, &have).err().unwrap_or_else(|| panic!("{typed:?} is not a place"));
            assert_eq!(refused.note, ADDRESS_NOT_VALID, "the sentence never echoes the field: {name:?} {typed:?}");
            assert!(!refused.name_made, "{typed:?}");
        }
    }
    // A user with no host is a place for ssh to try, but it makes no name: so it is refused when the name was to be made from it.
    for typed in ["me@", "@"] {
        let refused = machine_to_add("", typed, &have).err().unwrap_or_else(|| panic!("{typed:?} makes no name"));
        assert_eq!(refused.note, ADDRESS_NOT_VALID, "{typed:?}");
    }
    // Nothing typed, or only spaces: the other sentence, which names the same forms.
    for typed in ["", "  ", "\t "] {
        assert_eq!(machine_to_add("", typed, &have).err().map(|refused| refused.note), Some(ADDRESS_MISSING.to_string()), "{typed:?}");
    }
}

#[test]
fn an_address_that_was_added_is_refused_with_the_name_of_its_computer() {
    let have = [machine("devbox", "me@devbox"), machine("studio", "me@studio.lan"), machine("padded", "  me@pad  ")];
    // The same place is the same computer, however it was typed: with spaces around it, in capitals, with a tab at its end.
    for typed in ["me@devbox", " me@devbox ", "ME@DEVBOX", "me@devbox\t"] {
        let refused = machine_to_add("", typed, &have).err().unwrap_or_else(|| panic!("{typed:?} is on the list"));
        assert_eq!(refused.note, "Already added as devbox", "{typed:?}");
        assert!(!refused.name_made, "the name is not what is to be changed, so its field stays shut: {typed:?}");
    }
    assert_eq!(machine_to_add("", "me@pad", &have).err().map(|refused| refused.note).as_deref(), Some("Already added as padded"));
    // A name that was given does not change what is said: it is the address that is there already.
    assert_eq!(machine_to_add("my box", "me@studio.lan", &have).err().map(|refused| refused.note).as_deref(), Some("Already added as studio"));
    // The same name and the same address: the address is said, since the name is not what is wrong.
    assert_eq!(machine_to_add("devbox", "me@devbox", &have).err().map(|refused| refused.note).as_deref(), Some("Already added as devbox"));
    // Another address with a name that is taken stays the name's refusal, and a new address is added.
    let refused = machine_to_add("devbox", "me@elsewhere", &have).expect_err("the name is taken");
    assert_eq!(refused.note, NAME_TAKEN);
    assert_eq!(machine_to_add("", "me@new", &have).ok(), Some(("new".to_string(), "me@new".to_string())));
}

#[test]
fn the_name_in_the_sentence_is_cut_whole_and_a_computer_with_no_name_is_not_named() {
    assert_eq!(address_taken(""), "Already added");
    assert_eq!(address_taken("   "), "Already added");
    // A trailing space is not part of the name.
    assert_eq!(address_taken("devbox "), "Already added as devbox");
    // At the count the name is whole; one over it is cut and says so.
    assert_eq!(address_taken(&"d".repeat(18)), format!("Already added as {}", "d".repeat(18)));
    assert_eq!(address_taken(&"d".repeat(19)), format!("Already added as {}\u{2026}", "d".repeat(18)));
    // 5,000 characters are one short line.
    let said = address_taken(&"n".repeat(5_000));
    assert_eq!(said, format!("Already added as {}\u{2026}", "n".repeat(18)));
    assert!(said.chars().count() <= ONE_LINE, "{said}");
    // Emoji: ten families of seven `char`s each are cut at two whole families (14 `char`s; a third would be 21), never inside one.
    let said = address_taken(&FAMILY.repeat(10));
    assert_eq!(said, format!("Already added as {}\u{2026}", FAMILY.repeat(2)));
    // Flags of two `char`s each: nine of them are 18.
    let flag = "\u{1f1f7}\u{1f1fa}";
    assert_eq!(address_taken(&flag.repeat(30)), format!("Already added as {}\u{2026}", flag.repeat(9)));
    // A letter with more marks than the count leaves nothing, and a bare ellipsis is better than half a letter.
    let marks = format!("e{}", "\u{301}".repeat(40));
    assert_eq!(address_taken(&marks), "Already added as \u{2026}");
    // The cut leaves no space before the ellipsis.
    assert_eq!(address_taken(&format!("{} tail", "d".repeat(17))), format!("Already added as {}\u{2026}", "d".repeat(17)));
}

#[test]
fn an_address_of_5000_characters_that_was_added_is_still_one_short_line() {
    let host = format!("me@{}", "h".repeat(5_000));
    let have = [machine("big", &host)];
    assert_eq!(machine_to_add("", &host, &have).err().map(|refused| refused.note).as_deref(), Some("Already added as big"));
    // And the name of a computer of 5,000 characters is cut.
    let have = [machine(&"n".repeat(5_000), "me@n.example")];
    let refused = machine_to_add("", "me@n.example", &have).expect_err("it is there");
    assert!(refused.note.starts_with("Already added as nnnn") && refused.note.chars().count() <= ONE_LINE, "{}", refused.note);
}

/// b961: a name that is TYPED is cut as the one made from an address is (b903): over `THIS_MAC_NAME_MOST` letters it is cut between whole
/// clusters and ends with an ellipsis, so the chip of the bar and the heading of the list of tabs never carry a name of 5,000 letters.
#[test]
fn a_name_that_is_typed_is_cut_at_the_most_a_heading_shows_and_says_it_was_cut() {
    let most = crate::sidebar::THIS_MAC_NAME_MOST;
    let added = |typed: &str, have: &[MachineConfig]| machine_to_add(typed, "me@devbox", have).ok();
    let kept = |name: String| Some((name, "me@devbox".to_string()));
    // At the count the name is whole; one over is cut, and the cut with its ellipsis is the count.
    assert_eq!(added(&"n".repeat(most), &[]), kept("n".repeat(most)));
    assert_eq!(added(&"n".repeat(most + 1), &[]), kept(format!("{}\u{2026}", "n".repeat(most - 1))));
    // 5,000 letters are one short name, and the place that ssh goes to is not cut.
    assert_eq!(added(&"n".repeat(5_000), &[]), kept(format!("{}\u{2026}", "n".repeat(most - 1))));
    let huge = format!("me@{}", "h".repeat(5_000));
    assert_eq!(machine_to_add(&"n".repeat(5_000), &huge, &[]).ok().map(|(_, host)| host), Some(huge));
    // Emoji: a family is seven `char`s and a name of 39 holds five of them whole (35); a sixth would be 42, so it is never cut through.
    assert_eq!(added(&FAMILY.repeat(10), &[]), kept(format!("{}\u{2026}", FAMILY.repeat(5))));
    // The cut leaves no space before the ellipsis.
    assert_eq!(added(&format!("{} tail of the name", "d".repeat(most - 2)), &[]), kept(format!("{}\u{2026}", "d".repeat(most - 2))));
    // What is compared with the names on the list is the name that is kept: a second long name that starts as the first did is the same name.
    let have = [machine(&format!("{}\u{2026}", "n".repeat(most - 1)), "me@other")];
    let refused = machine_to_add(&"n".repeat(60), "me@devbox", &have).expect_err("the kept name is taken");
    assert_eq!(refused.note, NAME_TAKEN);
    assert!(!refused.name_made, "the name was typed, so its field stays as it was");
}
