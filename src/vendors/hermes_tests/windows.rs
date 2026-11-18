//! Item 7, Windows: nothing is written of it, because no saved page says whether `hermes` runs there or by what name.

use super::hermes;
use crate::vendors::windows::{OnWindows, Way, install_here, words_here};

#[test]
fn nothing_is_said_of_windows_so_no_line_and_no_words_are_shown_for_it_there() {
    let spec = hermes();
    assert_eq!(spec.windows, OnWindows::UNKNOWN);
    assert_eq!(spec.windows.way, Way::Unknown);
    assert!(install_here(spec).is_empty(), "there is no line of its own to show, and a line that a Unix shell runs is never offered on Windows");
    assert_eq!(words_here(spec), None, "and no words that say it has no way there: that would be a claim too");
}
