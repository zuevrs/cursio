//! What the box that a computer is renamed in makes of what is typed (`machine_to_rename`): the new name, nothing to change, or the one refusal.

use super::computer_rename::machine_to_rename;
use super::computers::{NAME_TAKEN, machine_to_add};
use super::*;

fn have() -> Vec<MachineConfig> {
    ["box", "studio", "Build Server"]
        .iter()
        .map(|name| MachineConfig { name: (*name).into(), host: format!("me@{}", name.replace(' ', "-")), command: None, ssh_args: Vec::new(), watch: false })
        .collect()
}

#[test]
fn a_new_name_is_taken_trimmed_and_the_same_name_or_none_is_nothing_to_change() {
    assert_eq!(machine_to_rename("box", "  tower ", &have()).ok().flatten().as_deref(), Some("tower"), "the name is as it was typed, without the spaces round it");
    for nothing in ["", "   ", "box", " box ", "\t"] {
        assert!(matches!(machine_to_rename("box", nothing, &have()), Ok(None)), "{nothing:?} changes nothing");
    }
    assert_eq!(machine_to_rename("box", "BOX", &have()).ok().flatten().as_deref(), Some("BOX"), "the same name in other letters is a change: the computer has no other claim to it");
}

#[test]
fn a_name_that_another_computer_has_is_refused_with_the_one_sentence_the_form_of_a_new_computer_says() {
    for taken in ["studio", "STUDIO", " Studio ", "build server", "Build-Server", "build   server"] {
        let refused = machine_to_rename("box", taken, &have()).expect_err(&format!("{taken:?} is the name of another computer"));
        assert_eq!(refused.note, NAME_TAKEN, "{taken:?}");
        assert!(!refused.name_made, "{taken:?}: the name was typed, not made");
    }
}

/// A name is compared in the one form of the letters (`fold::lower`): a computer that is called by a letter and its mark apart has the name that the same letter written as one asks for.
#[test]
fn a_name_that_is_another_computers_with_a_letter_written_the_other_way_is_refused() {
    let mut have = have();
    have.push(MachineConfig { name: "Cafe\u{301} Box".into(), host: "me@cafe-box".into(), command: None, ssh_args: Vec::new(), watch: false });
    let refused = machine_to_rename("box", "caf\u{e9}-box", &have).expect_err("the name is the other computer's, in the other spelling");
    assert_eq!(refused.note, NAME_TAKEN);
}

#[test]
fn a_name_that_is_too_long_is_cut_as_the_name_of_a_new_computer_is() {
    let long = "n".repeat(60);
    let cut = machine_to_rename("box", &long, &have()).ok().flatten().expect("a long name is cut and taken");
    assert!(cut.chars().count() <= crate::sidebar::THIS_MAC_NAME_MOST, "{cut}");
    assert!(cut.ends_with('\u{2026}'), "the cut says it is one: {cut}");
}

/// The form of a new computer holds the names up as the rename does (`same_name`): the file finds a computer by its name with a dash for a space and in the one form of the letters, so a computer
/// that is added under a name that is another one's in those ways would be asked for by a name that two of them have, and the change of the first would be made on the second.
#[test]
fn a_name_that_another_computer_has_is_refused_to_a_new_computer_as_to_a_renamed_one() {
    let mut have = have();
    have.push(MachineConfig { name: "Cafe\u{301} Box".into(), host: "me@cafe-box".into(), command: None, ssh_args: Vec::new(), watch: false });
    for taken in ["studio", "STUDIO", " Studio ", "build server", "Build-Server", "build   server", "caf\u{e9}-box"] {
        let refused = machine_to_add(taken, "me@elsewhere.example", &have).expect_err(&format!("{taken:?} is the name of another computer"));
        assert_eq!(refused.note, NAME_TAKEN, "{taken:?}");
        assert!(!refused.name_made, "{taken:?}: the name was typed, not made");
    }
    assert_eq!(machine_to_add("tower", "me@elsewhere.example", &have).ok(), Some(("tower".to_string(), "me@elsewhere.example".to_string())), "a name that no computer has is taken");
}
