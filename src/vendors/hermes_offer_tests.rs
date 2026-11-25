//! Whether Cursio offers to set Hermes's hooks up on a system, and that the offer and the refusal are one answer. Hermes was never run on Windows to see how it reads its hooks, so every verb of
//! `command_at` says why and writes nothing there (`hermes_hooks_tests::on_windows_every_verb_says_why_and_writes_nothing`); what a head, a page and the first run's list offer must then be nothing,
//! and never a `Set up` that a press turns down. The system is a parameter of every call here, so the tests run on every system and prove both halves where they are built.

use super::VendorHooks;
use super::hermes_hooks::{ALLOWLIST_FILE, CONFIG_FILE, HOOKS, command_at_on, offered_on, refusal_on, standing_on};
use crate::install::Hooked;
use crate::testkit::scratch::Scratch;

const CONFIG: &str = "model:\n  default: glm-5.3-flash\n";

/// A folder as Hermes makes it the first time it runs: its settings, with keys of the person's own and none of Cursio's.
fn folder_with_config(name: &str) -> Scratch {
    let folder = Scratch::new(name);
    folder.create();
    std::fs::write(folder.join(CONFIG_FILE), CONFIG).unwrap();
    folder
}

/// Whether a head, a page or a list answers with a `Set up` for what the card said of the folder: the one rule that all of them turn it into a standing by.
fn offers(hooked: &Hooked, program_here: bool) -> bool {
    crate::welcome::standing_of(hooked, program_here).can_set_up()
}

#[test]
fn the_setup_of_hermes_is_offered_on_a_mac_and_not_on_windows() {
    assert!(offered_on(false), "a Mac or a Linux: Hermes was run there, and how it reads its hooks was seen");
    assert!(!offered_on(true), "Windows: Hermes was never run there to see how it reads its hooks");
    assert_eq!(refusal_on(false), None, "where it is offered, nothing is said against it");
    assert!(refusal_on(true).is_some_and(|why| why.contains("never run on Windows")), "where it is not, the words say why");
}

#[test]
fn where_the_setup_is_not_offered_every_verb_says_why_and_writes_nothing_and_the_folder_answers_with_no_offer() {
    let folder = folder_with_config("hermes_offer_windows");
    let why = refusal_on(true).expect("Windows has words for it");
    for verb in ["status", "install", "uninstall"] {
        for dry in [false, true] {
            let (lines, problem) = command_at_on(true, &folder, verb, dry);
            assert!(lines.is_empty(), "{verb} dry {dry}: {lines:?}");
            assert_eq!(problem.as_deref(), Some(why), "{verb} dry {dry}");
        }
    }
    let mut names: Vec<String> = std::fs::read_dir(&*folder).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    assert_eq!(names, [CONFIG_FILE], "nothing is made beside the config, least of all the consent for hooks that were not put in");
    assert_eq!(std::fs::read_to_string(folder.join(CONFIG_FILE)).unwrap(), CONFIG, "and the config is as it was");
    assert!(!folder.join(ALLOWLIST_FILE).exists());
    // The folder is looked at and answers with the same words, and no standing that a head, a page or a list turns into a `Set up`.
    assert_eq!(standing_on(true, &folder).0, Hooked::Unreadable(why.to_string()));
    assert_eq!(HOOKS.refusal_here(), refusal_on(cfg!(windows)), "the card's answer on this system is the function's");
}

#[test]
fn what_is_refused_is_never_offered_and_what_is_offered_is_not_refused_for_the_system() {
    for windows in [false, true] {
        let there = folder_with_config(&format!("hermes_offer_there_{windows}"));
        let gone = Scratch::new(&format!("hermes_offer_gone_{windows}"));
        for (what, folder) in [("a folder with its config", &*there), ("a folder that is not there", &*gone)] {
            let (hooked, _) = standing_on(windows, folder);
            let (_, problem) = command_at_on(windows, folder, "install", true);
            // A press can be turned down for other reasons too (a Hermes that never ran has no config to put the block in): only the refusal that the system gives is the question here.
            let words = refusal_on(windows);
            let refused_for_the_system = words.is_some() && problem.as_deref() == words;
            for program_here in [false, true] {
                let offered = offers(&hooked, program_here);
                if refused_for_the_system {
                    assert!(!offered, "windows {windows}, {what}, program here {program_here}: refused ({problem:?}) and still offered ({hooked:?})");
                }
                if offered {
                    assert!(!refused_for_the_system, "windows {windows}, {what}, program here {program_here}: offered ({hooked:?}) and refused ({problem:?})");
                }
            }
            assert_eq!(refused_for_the_system, !offered_on(windows), "windows {windows}, {what}: the refusal for the system is the function's answer: {problem:?}");
        }
    }
}

#[test]
fn where_the_setup_is_offered_a_hermes_that_was_run_is_offered_it_as_it_was() {
    let folder = folder_with_config("hermes_offer_mac");
    assert_eq!(standing_on(false, &folder).0, Hooked::No, "a config with nothing of Cursio's in it");
    assert!(offers(&standing_on(false, &folder).0, false) && offers(&standing_on(false, &folder).0, true));
    let gone = Scratch::new("hermes_offer_mac_gone");
    assert_eq!(standing_on(false, &gone).0, Hooked::NotHere, "a folder that is not there: Hermes is not here");
}
