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
fn a_capsule_stands_in_the_middle_of_its_row_with_the_same_air_above_and_below_it_and_a_chip_in_the_middle_of_that() {
    // MENDED to the new fact (the capsule-size pack, his A1163b, rule 8): the room above a capsule and below it is half of what the capsule leaves (6 along the top, 4 in the compact look), and a
    // tab's chip stands in the middle of the same row, two points in from the capsules at each side. The two lines of the foot (8 above and below its capsules, a chip as thick as the capsule) are DELETED
    // by the one-plate pack (his A1176b, rule 8: a pin of a size that a deliberate change breaks): the foot has the strip's capsules and chips now, which the next test reads as what they are
    // (the same), and the room of its row is read by `strip_bottom_tests` from where the row stands, never as a number.
    for (place, row, air, inset) in [("strip, comfortable", TOP_ROW_COMFORTABLE.strip, 6.0, 2.0), ("strip, compact", TOP_ROW_COMPACT.strip, 4.0, 2.0)] {
        assert_eq!((row.row - row.capsule) / 2.0, air, "{place}: a capsule of {} in a row of {}", row.capsule, row.row);
        assert_eq!((row.capsule - row.chip) / 2.0, inset, "{place}: a chip of {} in a capsule of {}", row.chip, row.capsule);
    }
}

#[test]
fn the_foot_is_the_bar_along_the_top_turned_over_so_it_has_the_capsules_and_the_chips_of_the_strip() {
    // His A1176b, «в боттом строке не очень выглядит. не как у верхнего»: the foot had capsules of 26 and chips of 24 beside the strip's 34 and 28, so the same tile and the same close stood in a chip with
    // a fifth of the room they have along the top. A relation and no number: whatever the strip's capsule and chip are, the foot's are those, in both looks; what the row at the foot has of its own is its
    // height and the room before its first piece (`foot_lead`: the top keeps the window's buttons clear, the foot has none), and each of those is said with its reason in the table.
    for (look, rows, _) in DENSITY_METRICS {
        assert_eq!((rows.foot.capsule, rows.foot.chip), (rows.strip.capsule, rows.strip.chip), "{look:?}: the foot's capsules and chips are the strip's");
        assert!(rows.foot.row > rows.foot.capsule, "{look:?}: a row at the foot holds its capsule");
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
