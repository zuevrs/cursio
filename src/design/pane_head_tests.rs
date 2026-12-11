//! The head of a pane in its two styles (`pane_style`, `build104` t7): comfortable is the head as it always was, compact is one step lower in
//! each number and still holds a button with the room a control keeps, the style in force is read from one place, and it is not the density of
//! the rows (`scale.rs`), which this setting leaves as it is.

use super::*;
use crate::config::{Density, PaneStyle};

/// Puts the style back when a test is done: in the test binary the style is a thread's own, and a thread may run more than one test.
struct Restore;

impl Drop for Restore {
    fn drop(&mut self) {
        set_pane_style(PaneStyle::Comfortable);
    }
}

#[test]
fn the_style_in_force_is_read_from_one_place_and_the_density_of_the_rows_is_not_touched() {
    let _restore = Restore;
    assert_eq!(pane_style(), PaneStyle::Comfortable, "a window starts as the file's default");
    assert_eq!(pane_head(), PANE_HEAD_COMFORTABLE);
    set_pane_style(PaneStyle::Compact);
    assert_eq!(pane_style(), PaneStyle::Compact);
    assert_eq!(pane_head(), PANE_HEAD_COMPACT);
    assert_eq!(crate::scale::density(), Density::Comfortable, "the rows of the lists are the other setting's");
    set_pane_style(PaneStyle::Comfortable);
    assert_eq!(pane_head(), PANE_HEAD_COMFORTABLE);
}
