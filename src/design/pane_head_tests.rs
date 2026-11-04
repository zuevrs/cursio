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
fn the_comfortable_head_is_the_head_as_it_always_was() {
    assert_eq!(PANE_HEAD_COMFORTABLE, PaneHead { height: 36.0, left: 14.0, right: 8.0, gap: 8.0 });
    assert_eq!(PANE_HEAD_COMFORTABLE.pad(), 22.0, "the padding that the head's arithmetic of widths took off before the style was a choice");
}

#[test]
fn the_compact_head_is_one_step_lower_and_narrower_in_each_number_and_keeps_the_room_a_button_needs() {
    let (roomy, tight) = (PANE_HEAD_COMFORTABLE, PANE_HEAD_COMPACT);
    assert!(tight.height < roomy.height && tight.left < roomy.left && tight.right < roomy.right && tight.gap < roomy.gap, "{tight:?} against {roomy:?}");
    assert_eq!(roomy.height - tight.height, XS, "one step of the ladder of the frame");
    // A button of the head, and the name's hit area, are 24 tall: they keep the least room a control keeps above and below them.
    assert!(tight.height - crate::controls::ICON_BUTTON >= 2.0 * XS, "{}", tight.height);
    // The padding goes down by the same step as the height on the side of the tile, and by half a step on the side of the buttons and between the
    // pieces: a gap of 6 keeps the pieces of the head further apart than the buttons are from each other (`rhythm::BETWEEN_BUTTONS`, 4 since build133 t4).
    assert_eq!(roomy.left - tight.left, XS);
    assert_eq!((roomy.right - tight.right, roomy.gap - tight.gap), (XS / 2.0, XS / 2.0));
    assert!(tight.gap >= 6.0, "{}", tight.gap);
    // Whole points, so that an edge stays sharp on a screen with two device pixels to the point.
    for number in [tight.height, tight.left, tight.right, tight.gap] {
        assert_eq!(number.fract(), 0.0, "{number}");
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
