//! The window's top row in its two looks (`design22_one_row_chrome`): the bar's height is one table, read from one place; the compact look lowers it with the head and a
//! control of the bar keeps the room a control keeps; and what a Thread has above its card is the bar's row alone while the head stands in that row (the ONE row of the owner's
//! way A) and the bar and the head together while it does not.

use super::*;
use crate::config::PaneStyle;

/// Puts the look back when a test is done: in the test binary the style is a thread's own, and a thread may run more than one test.
struct Restore;

impl Drop for Restore {
    fn drop(&mut self) {
        set_pane_style(PaneStyle::Comfortable);
    }
}

/// How many points above its card a Thread has, of the window's frame: the bar's row and the head's together while the head stands inside the card (two rows), the bar's
/// row alone while the head stands in it (one row).
fn rows_above_the_card(bar: TopRow, head: PaneHead, head_in_the_row: bool) -> f32 {
    if head_in_the_row { bar.bar } else { bar.bar + head.height }
}

#[test]
fn the_comfortable_row_is_the_bar_as_it_always_was() {
    assert_eq!(TOP_ROW_COMFORTABLE, TopRow { bar: 44.0 });
    assert_eq!(TOP_ROW_COMFORTABLE.bar, crate::workspace::BAR_HEIGHT, "the bar's own constant is this row");
}

#[test]
fn the_compact_row_is_six_lower_and_a_control_of_the_bar_keeps_five_above_and_below_it() {
    let (roomy, tight) = (TOP_ROW_COMFORTABLE, TOP_ROW_COMPACT);
    assert_eq!(roomy.bar - tight.bar, 6.0, "six lower: the head goes four lower and the buttons of the bar are four points taller than the head's");
    assert!((tight.bar - rhythm::CONTROL) / 2.0 >= 5.0, "a control of the bar (28) keeps 5 above and below it: {}", tight.bar);
    // The head that stands in the row has a button of 24 in it: it keeps what the compact head's own buttons keep, and more.
    assert!(tight.bar - crate::controls::ICON_BUTTON > PANE_HEAD_COMPACT.height - crate::controls::ICON_BUTTON, "{}", tight.bar);
    assert!(tight.bar > PANE_HEAD_COMPACT.height, "the row is taller than the head it replaces");
    for number in [tight.bar, roomy.bar] {
        assert_eq!(number.fract(), 0.0, "whole points, so that an edge stays sharp: {number}");
    }
}

#[test]
fn the_top_row_is_read_from_one_place_and_follows_the_look_of_the_heads() {
    let _restore = Restore;
    assert_eq!(top_row(), TOP_ROW_COMFORTABLE, "a window starts as the file's default");
    for (style, row, head) in DENSITY_METRICS {
        set_pane_style(style);
        assert_eq!((top_row(), pane_head()), (row, head), "{style:?}: the row and the head of a look are read together");
    }
    assert_eq!(DENSITY_METRICS.map(|(style, ..)| style), [PaneStyle::Comfortable, PaneStyle::Compact]);
    assert_eq!(density_metrics(PaneStyle::Comfortable), (TOP_ROW_COMFORTABLE, PANE_HEAD_COMFORTABLE));
    assert_eq!(density_metrics(PaneStyle::Compact), (TOP_ROW_COMPACT, PANE_HEAD_COMPACT));
}

#[test]
fn what_a_thread_gives_up_above_its_card_is_the_bar_alone_in_one_row_and_both_in_two() {
    // Comfortable: today's two rows are 80 points (44 and 36); the head in the bar's row gives the head back, 36.
    let (_, row, head) = DENSITY_METRICS[0];
    assert_eq!((rows_above_the_card(row, head, false), rows_above_the_card(row, head, true)), (80.0, 44.0));
    // Compact: the two rows are 70 now (38 and 32; they were 76 with the bar at 44), and one row is 38.
    let (_, row, head) = DENSITY_METRICS[1];
    assert_eq!((rows_above_the_card(row, head, false), rows_above_the_card(row, head, true)), (70.0, 38.0));
}
