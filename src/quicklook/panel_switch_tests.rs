//! The switch that starts the system's panel in the window's own process (`quicklook::in_window`): off unless it says `1`, so that a Mac where nobody has looked at that panel
//! in a window of Cursio's is shown the files by the child program, as it always was.

use super::*;
use std::ffi::OsStr;

#[test]
fn the_panel_in_the_window_is_asked_for_by_the_switch_set_to_one_and_by_nothing_else() {
    assert!(!wants_the_panel(None), "no switch: the child program shows the files");
    assert!(wants_the_panel(Some(OsStr::new("1"))));
    for other in ["", "0", "true", "yes", "11", " 1"] {
        assert!(!wants_the_panel(Some(OsStr::new(other))), "{other:?} is not the word for it");
    }
}
