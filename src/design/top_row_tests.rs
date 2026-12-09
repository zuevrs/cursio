//! The window's rows of tabs in their two looks (`design22_one_row_chrome`): the heights are one table with a name for each place (the strip in the bar, the row at the foot, the title row),
//! read from one place; the compact look lowers the strip with the head and a control of the bar keeps the room a control keeps; and what a Thread has above its card is the bar's row alone
//! while the head stands in that row (the ONE row of the owner's way A) and the bar and the head together while it does not.

use super::*;
use crate::config::PaneStyle;

/// Puts the look back when a test is done: in the test binary the style is a thread's own, and a thread may run more than one test.
struct Restore;

impl Drop for Restore {
    fn drop(&mut self) {
        set_pane_style(PaneStyle::Comfortable);
    }
}

/// How many points above its card a Thread has, of the window's frame, with a bar `bar` high: the bar's row and the head's together while the head stands inside the card (two rows), the
/// bar's row alone while the head stands in it (one row).
fn rows_above_the_card(bar: f32, head: PaneHead, head_in_the_row: bool) -> f32 {
    if head_in_the_row { bar } else { bar + head.height }
}

#[test]
fn a_capsule_stands_in_the_middle_of_its_row_with_the_same_air_above_and_below_it() {
    // MENDED to the new fact (his A1336, rule 8): the room above a capsule and below it is half of what the capsule leaves (6 along the top, 4 in the compact look). The line that said a tab's chip stands
    // two points in from the capsules at each side is DELETED with the chip's own thickness: a tab's chip and a capsule are one thickness in the row now (`ChipRow`), and the chip of a tab that stands in a
    // capsule is derived from it (`strip_capsules::plate_in`). The test that said the foot has the strip's capsules and chips is DELETED as well: the foot has no row of its own in the table any more.
    for (place, row, air) in [("strip, comfortable", TOP_ROW_COMFORTABLE.strip, 6.0), ("strip, compact", TOP_ROW_COMPACT.strip, 4.0)] {
        assert_eq!((row.row - row.capsule) / 2.0, air, "{place}: a capsule of {} in a row of {}", row.capsule, row.row);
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
    // Comfortable: the two rows of a window with the list are 78 points (the title row 42 and the head 36; they were 80 with the bar at 44), a window with the strip in its bar has 82 (46 and 36),
    // and the head in the bar's row gives the head back.
    let (_, row, head) = DENSITY_METRICS[0];
    assert_eq!((rows_above_the_card(row.title, head, false), rows_above_the_card(row.title, head, true)), (78.0, 42.0));
    assert_eq!(rows_above_the_card(row.strip.row, head, false), 82.0);
    // Compact: the two rows are 74 now (42 and 32; they were 70 with the bar at 38), 72 with the strip in the bar (40 and 32), and one row is 42.
    let (_, row, head) = DENSITY_METRICS[1];
    assert_eq!((rows_above_the_card(row.title, head, false), rows_above_the_card(row.title, head, true)), (74.0, 42.0));
    assert_eq!(rows_above_the_card(row.strip.row, head, false), 72.0);
}
