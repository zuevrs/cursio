//! Item 7, Windows: nothing is written of it but where its installer is, because no saved page says whether `hermes` runs there or by what name; the script that installs it for Windows was
//! seen at its address on 2026-11-21, and the card says that in words.

use super::hermes;
use crate::vendors::windows::{OnWindows, Way, install_for, words_here};

// Mended to the new fact (the real look of 2026-11-21: `https://hermes-agent.nousresearch.com/install.ps1` is the installer for Windows, and the script of its Unix line refuses Windows): the card said
// nothing of Windows (`OnWindows::UNKNOWN`) and showed no words. It says where the installer is, in words, and every other cell of the slice stays empty.
#[test]
fn only_where_its_installer_is_is_said_of_windows_so_no_line_and_those_words_are_shown_for_it_there() {
    let spec = hermes();
    let words = spec.windows.install_words.expect("its card says where its installer for Windows is");
    // The address is the fact; the sentence around it is the window's own and is not pinned.
    assert!(words.contains("https://hermes-agent.nousresearch.com/install.ps1"), "{words}");
    assert_eq!(spec.windows, OnWindows { install_words: Some(words), ..OnWindows::UNKNOWN }, "every other cell of the slice stays empty");
    assert_eq!(spec.windows.way, Way::Unknown);
    assert!(install_for(spec, true).is_empty(), "the line of its card runs a Unix shell and its installer refuses Windows, so a PC is shown no line");
    assert_eq!(install_for(spec, false).len(), 1, "every other system has the line of the card");
    assert_eq!(words_here(spec), if cfg!(windows) { Some(words) } else { None }, "the words are said on Windows, and nowhere else");
}
