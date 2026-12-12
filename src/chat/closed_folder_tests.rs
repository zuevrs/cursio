//! What the window knows of the note of a folder that macOS keeps from the app (`chat::closed_folder`): the words that the engine says are known again by those words, in English and
//! in the language of the window, and no other note is taken for it.

use super::closed_folder::{KEPT_BY_MACOS, is_kept_by_macos, kept_by_macos};
use crate::i18n::Lang;

#[test]
fn the_note_made_for_a_folder_is_known_again_by_its_words_and_no_other_note_is() {
    for shown in ["~/Documents/app", "/Volumes/Work Drive/app", "~/Desktop/caf\u{e9}", "~"] {
        let note = kept_by_macos(shown);
        assert!(note.contains(shown), "the note names the folder: {note}");
        assert!(is_kept_by_macos(&note), "{note}");
    }
    for other in [
        // The other refusal of a folder, which a pane of System Settings does not mend, and the note of a folder that is gone.
        "Cursio is not allowed to read ~/closed, so the agent cannot work there. Allow access to the folder, then start a new Thread.",
        "The folder of this Thread is gone. Start a new Thread in the project to go on.\n~/Documents/app is not there any more.",
        // Words that begin or end as the note does and are not all of it.
        "macOS keeps ~/Documents/app from Cursio",
        "so the agent cannot work there. Open System Settings, Privacy & Security, Files & Folders, switch Cursio on, then start a new Thread.",
        "",
    ] {
        assert!(!is_kept_by_macos(other), "{other}");
    }
}

#[test]
fn words_with_no_folder_between_their_two_ends_are_no_note_of_a_folder() {
    assert!(!is_kept_by_macos(&KEPT_BY_MACOS.replace("{shown}", "")));
}

#[test]
fn a_window_that_speaks_russian_knows_the_note_that_a_server_said_in_english_as_well_as_its_own() {
    let english = kept_by_macos("~/Documents/app");
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let russian = kept_by_macos("~/Documents/app");
    assert_ne!(english, russian, "the table has the words of this note");
    assert!(russian.contains("~/Documents/app"), "{russian}");
    assert!(is_kept_by_macos(&english), "what a server of this person's said, in English: {english}");
    assert!(is_kept_by_macos(&russian), "what this window said itself: {russian}");
}
