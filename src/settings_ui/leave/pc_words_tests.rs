//! Tests only: what the two sheets say as a PC says it, with no window (`leave.rs`). The words are made by plain functions of what the one button does and which system the sheet speaks for, so
//! each way of the button, and each state that the system changes, is read here as a plain value: the PC's words are a PC's (the Recycle Bin, Explorer, the uninstaller of Setup, no Mac, no
//! Trash, no Finder, no Applications), the Mac's words are the Mac's, and the two ways out of a PC say which of them it is before the button is pressed.

use super::*;
use crate::testkit::pc_keys::as_a_pc;
use crate::uninstall::pc::Leaving;

/// The folder of an install, as the PC writes it (the text is the same wherever the test runs).
fn folder() -> PathBuf {
    PathBuf::from("C:\\Users\\someone\\AppData\\Local\\Programs\\Cursio")
}

/// What a card of a PC does not say: the words of a Mac.
const MAC_WORDS: [&str; 4] = ["Trash", "Finder", "Mac", "Applications"];

/// What a card of a Mac does not say: the words of a PC.
const PC_WORDS_OF_THE_BUTTON: [&str; 5] = ["Recycle", "Explorer", "uninstaller", "Setup", "zip"];

fn the_ways_of_a_pc() -> [Last; 4] {
    [Last::Uninstaller(folder().join("unins000.exe")), Last::Recycle(folder()), Last::Show(folder()), Last::NoApp]
}

#[test]
fn the_two_ways_out_of_a_pc_say_which_of_them_the_button_is_before_it_is_pressed() {
    let (setup, setup_button) = last_says(Some(&Last::Uninstaller(folder().join("unins000.exe"))), false, false, true);
    let (zip, zip_button) = last_says(Some(&Last::Recycle(folder())), false, false, true);
    assert!(setup.contains("came with Setup") && setup.contains("starts the uninstaller") && setup.contains("asks once more"), "{setup}");
    // What the uninstaller takes away is said before it is started, so that its own question is no surprise.
    assert!(setup.contains("Start menu entry") && setup.contains("PATH"), "{setup}");
    assert_eq!(setup_button, "Quit and start the uninstaller");
    assert!(zip.contains("unpacked from a zip") && zip.contains("Recycle Bin") && zip.contains("put it back"), "{zip}");
    assert!(zip.ends_with(&folder().display().to_string()), "the folder that goes is named, last, so that a long path breaks nothing after it: {zip}");
    assert_eq!(zip_button, "Quit and move Cursio to the Recycle Bin");
    assert_ne!(setup, zip, "the line is what tells the two apart");
    assert_ne!(setup_button, zip_button, "and so is the button");
    // Where nothing here may move the folder, the line says that and what is left to do, and the button shows it.
    let (shared, shown) = last_says(Some(&Last::Show(folder())), false, false, true);
    assert!(shared.contains("holds more than Cursio's own files") && shared.contains(&folder().display().to_string()), "{shared}");
    assert_eq!(shown, "Show in Explorer");
    let (not_started, shown) = last_says(Some(&Last::Show(folder())), true, false, true);
    assert!(not_started.contains("take it away from there yourself"), "{not_started}");
    assert_eq!(shown, "Show in Explorer");
    // The button beside the data folder is not worded like this one: two buttons of a sheet that read alike do not say which folder each of them shows.
    assert_eq!(data_button(), "Show the data folder");
    assert_ne!(data_button(), shown);
    // A program that does not run from an install has nothing for the button to take away.
    for none in [Some(&Last::NoApp), None] {
        let (said, label) = last_says(none, false, false, true);
        assert!(said.contains("does not run from an install"), "{said}");
        assert_eq!(label, "Close");
    }
}

#[test]
fn while_the_button_acts_it_says_what_it_does_and_ends_in_dots() {
    let (_, starting) = last_says(Some(&Last::Uninstaller(folder().join("unins000.exe"))), false, true, true);
    let (_, quitting) = last_says(Some(&Last::Recycle(folder())), false, true, true);
    assert_eq!(starting, "Starting the uninstaller\u{2026}");
    assert_eq!(quitting, "Quitting Cursio\u{2026}");
}

#[test]
fn nothing_a_pc_says_of_its_button_is_a_mac_word_and_nothing_a_mac_says_is_a_pc_word() {
    let places = folder().display().to_string();
    for last in the_ways_of_a_pc() {
        for (failed, leaving) in [(false, false), (true, false), (false, true), (true, true)] {
            let (said, label) = last_says(Some(&last), failed, leaving, true);
            let said = said.replace(&places, "<place>");
            for word in MAC_WORDS {
                assert!(!said.contains(word) && !label.contains(word), "{word:?} in what a PC says over {last:?}: {said} / {label}");
            }
        }
    }
    let app = PathBuf::from("/Applications/Cursio.app");
    for last in [Last::Trash(app.clone()), Last::Show(app), Last::NoApp] {
        for (failed, leaving) in [(false, false), (true, false), (false, true), (true, true)] {
            let (said, label) = last_says(Some(&last), failed, leaving, false);
            for word in PC_WORDS_OF_THE_BUTTON {
                assert!(!said.contains(word) && !label.contains(word), "{word:?} in what a Mac says over {last:?}: {said} / {label}");
            }
        }
    }
}

#[test]
fn the_sentence_that_opens_the_card_follows_the_system_in_each_state_that_has_one() {
    for stage in [Stage::Reading, Stage::Refused, Stage::Asking] {
        let mac = lead_says(Which::Mac, stage, false).expect("the sheet of the Mac opens with a sentence in this state");
        // Mended to the new fact: the refusal is said by `os_words::system_words`, which answers for the system that the window is on, so the PC's is read as a PC (`as_a_pc`); the other two are chosen by `pc`.
        let pc = as_a_pc(|| lead_says(Which::Mac, stage, true)).expect("so does the sheet of a PC");
        assert!(mac.contains("this Mac") && !mac.contains("this PC"), "{stage:?}: {mac}");
        assert!(pc.contains("this PC") && !pc.contains("this Mac"), "{stage:?}: {pc}");
    }
    // The sheet of the agents says what it did of its agents and not of the system, but a window that keeps its data apart tells both sheets which system's folders it leaves alone.
    assert_eq!(lead_says(Which::Agents, Stage::Reading, true), lead_says(Which::Agents, Stage::Reading, false));
    assert!(as_a_pc(|| lead_says(Which::Agents, Stage::Refused, true)).is_some_and(|said| said.contains("this PC") && !said.contains("this Mac")));
    assert!(lead_says(Which::Agents, Stage::Refused, false).is_some_and(|said| said.contains("this Mac")));
    // What has happened, and what the sheet of the agents asks, is said by the card itself.
    for stage in [Stage::Running, Stage::Done] {
        assert_eq!(lead_says(Which::Mac, stage, true), None, "{stage:?}");
    }
    assert_eq!(lead_says(Which::Agents, Stage::Asking, true), None);
}

#[test]
fn what_the_button_does_on_a_pc_follows_how_the_copy_came() {
    let at = |name: &str| PathBuf::from(name);
    assert_eq!(last_on_a_pc(Leaving::Setup(at("a\\unins000.exe"))), Last::Uninstaller(at("a\\unins000.exe")));
    assert_eq!(last_on_a_pc(Leaving::Folder(at("a"))), Last::Recycle(at("a")));
    assert_eq!(last_on_a_pc(Leaving::Shared(at("a"))), Last::Show(at("a")));
    assert_eq!(last_on_a_pc(Leaving::Nothing), Last::NoApp);
}

#[test]
fn a_window_that_runs_as_a_pc_titles_the_sheet_and_tells_its_row_as_a_pc_does() {
    assert_eq!(as_a_pc(|| Which::Mac.title()), "Remove Cursio from this PC");
    let (about, words) = as_a_pc(mac_row);
    assert!(about.contains("this PC") && !about.contains("Mac") && !about.contains("Trash"), "{about}");
    assert!(words.contains("recycle") && words.contains("uninstaller") && !words.contains("trash") && !words.contains(" mac "), "{words}");
    assert!(as_a_pc(on_a_pc), "a test that runs as a PC is asked as one");
}
