//! Calling a computer by another name in the file (`Change::RenameMachine`, `Pick::RenameMachine`): the entry, its forwards, the schedules that run on it and its place in the order follow the
//! name, and what is not about the name stays as the person wrote it.

use super::*;

const FILE: &str = r#"machine_order = ["box", "studio"]

[[machine]]
name = "box"
host = "me@box.example" # the build box
watch = true

[[machine]]
name = "studio"
host = "me@studio.local"

[[forward]]
name = "box:3000"
machine = "box"
local = 3000

[[forward]]
name = "studio:8080"
machine = "studio"
local = 8080

[[schedule]]
name = "nightly"
when = "daily 03:00"
command = "make"
project = "~/app"
machine = "box"
"#;

fn renamed(from: &str, to: &str) -> Result<String, String> {
    apply(FILE, &Pick::RenameMachine { from: from.into(), to: to.into() }.changes())
}

#[test]
fn a_rename_changes_the_name_of_the_computer_and_every_place_that_names_it_and_nothing_else() {
    let text = renamed("box", "build box").expect("a computer of the list can be renamed");
    let config = Config::parse(&text).expect("what is written reads back");
    let names: Vec<&str> = config.machines.iter().map(|machine| machine.name.as_str()).collect();
    assert_eq!(names, ["build box", "studio"], "the computer has its new name, and its place in the order is the one it had: {text}");
    let first = &config.machines[0];
    assert_eq!((first.host.as_str(), first.watch), ("me@box.example", true), "the host and the watch are the computer's, and a name is no reason to move them");
    assert!(text.contains("# the build box"), "what is said beside a line stays: {text}");
    let forwards: Vec<(&str, &str)> = config.forwards.iter().map(|forward| (forward.name.as_str(), forward.machine.as_str())).collect();
    assert_eq!(forwards, [("build box:3000", "build box"), ("studio:8080", "studio")], "the port that led to the computer leads to it by its new name; the other is not touched");
    assert!(text.contains("machine = \"build box\"") && !text.contains("machine = \"box\""), "the schedule that runs on it runs on it by its new name: {text}");
    assert_eq!(text.matches("machine = \"build box\"").count(), 2, "the forward and the schedule, no more: {text}");
    assert!(text.contains("name = \"studio\"") && text.contains("machine = \"studio\""), "the other computer is as it was");
}

#[test]
fn a_name_that_another_computer_has_is_refused_in_any_case_and_a_computer_that_is_not_there_is_named() {
    for taken in ["studio", "Studio", " STUDIO "] {
        let refused = renamed("box", taken).expect_err("two computers do not share a name");
        assert!(refused.to_lowercase().contains("studio"), "{taken:?}: the refusal names the name: {refused}");
    }
    let missing = renamed("nothing", "other").expect_err("a computer that is not on the list cannot be renamed");
    assert!(missing.contains("nothing"), "{missing}");
}

/// A name is compared in the one form of the letters (`fold::lower`): a computer that the file calls by a letter and its mark apart is found by the same letter written as one, and a name that is
/// the same letter the other way is taken.
#[test]
fn a_computer_is_found_and_a_name_is_taken_in_either_spelling_of_a_letter() {
    let file = "[[machine]]\nname = \"cafe\\u0301\"\nhost = \"me@box.example\"\n\n[[machine]]\nname = \"studio\"\nhost = \"me@studio.local\"\n";
    let after = apply(file, &Pick::RenameMachine { from: "caf\u{e9}".into(), to: "tower".into() }.changes()).expect("the computer is found by its name written the other way");
    assert!(after.contains("name = \"tower\"") && !after.contains("cafe"), "{after}");
    let refused = apply(file, &Pick::RenameMachine { from: "studio".into(), to: "caf\u{e9}".into() }.changes()).expect_err("the name that the other computer has, written the other way, is taken");
    // Mended to the new fact: the file is called the settings file in every sentence that names it.
    assert!(refused.contains("in the settings file already"), "{refused}");
}

#[test]
fn the_same_name_changes_nothing_and_a_change_of_case_is_a_rename() {
    assert_eq!(renamed("box", "box").expect("the same name is no change"), FILE);
    let text = renamed("box", "BOX").expect("a computer may be called by its name in other letters");
    assert!(text.contains("name = \"BOX\"") && !text.contains("name = \"box\""), "{text}");
    assert_eq!(Config::parse(&text).unwrap().machines[0].name, "BOX");
}

#[test]
fn a_rename_of_a_file_with_no_order_and_no_forward_is_the_entry_alone() {
    let text = "[[machine]]\nname = \"box\"\nhost = \"me@box.example\"\n";
    let after = apply(text, &Pick::RenameMachine { from: "box".into(), to: "tower".into() }.changes()).expect("renamed");
    assert_eq!(after, "[[machine]]\nname = \"tower\"\nhost = \"me@box.example\"\n", "no key is added for a name: {after}");
}

#[test]
fn the_three_refusals_of_a_rename_are_said_in_the_language_of_the_window() {
    use crate::i18n::{self, Lang};
    // Mended to the new fact: the file is called the settings file in every sentence that names it.
    assert_eq!(renamed("nowhere", "tower").expect_err("no such computer"), "no [[machine]] in the settings file is called nowhere");
    assert_eq!(renamed("box", "  ").expect_err("a name of blanks is none"), "a computer needs a name");
    assert_eq!(renamed("box", "Studio").expect_err("another computer has it"), "a [[machine]] called Studio is in the settings file already");

    let _speaking = i18n::forced::speak(Lang::Ru);
    assert_eq!(renamed("nowhere", "tower").expect_err("no such computer"), "в файле настроек нет [[machine]] с именем nowhere");
    assert_eq!(renamed("box", "  ").expect_err("a name of blanks is none"), "У компьютера должно быть имя");
    assert_eq!(renamed("box", "Studio").expect_err("another computer has it"), "[[machine]] с именем Studio уже есть в файле настроек");
}
