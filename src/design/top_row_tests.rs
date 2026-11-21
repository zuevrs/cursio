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
fn the_comfortable_table_has_a_height_for_the_strip_in_the_bar_the_row_at_the_foot_and_the_title_row() {
    // Rex Beta's own: 46 with chips of 34 (6 above and below) along the top, 42 with chips of 26 (8 above and below) at the foot, and the title row 42. The bar was 44 with chips of 28 for every place.
    assert_eq!(
        TOP_ROW_COMFORTABLE,
        TopRow { strip: ChipRow { row: 46.0, chip: 34.0 }, title: 42.0, foot: ChipRow { row: 42.0, chip: 26.0 }, foot_lead: 12.0 }
    );
    assert_eq!(TOP_ROW_COMFORTABLE.title, crate::workspace::BAR_HEIGHT, "the window's own constant is the title row");
}

#[test]
fn the_compact_table_lowers_the_strip_and_keeps_the_title_row_and_the_foot_where_they_are() {
    // The strip is 40 with chips of 32 (4 above and below); the title row and the foot's row stay 42 with the same chips of 26, and the row at the foot keeps 6 before its first piece, not 12.
    assert_eq!(
        TOP_ROW_COMPACT,
        TopRow { strip: ChipRow { row: 40.0, chip: 32.0 }, title: 42.0, foot: ChipRow { row: 42.0, chip: 26.0 }, foot_lead: 6.0 }
    );
    let (roomy, tight) = (TOP_ROW_COMFORTABLE, TOP_ROW_COMPACT);
    assert_eq!(roomy.strip.row - tight.strip.row, 6.0, "the strip's row is six lower");
    assert_eq!(roomy.strip.chip - tight.strip.chip, 2.0, "and its chip two");
    assert_eq!((roomy.title, roomy.foot), (tight.title, tight.foot), "the title row and the foot's row have one height in both looks");
    // A control of the bar (28) keeps 7 above and below it in the title row, and the head that stands in the row is lower than the row in the compact look as well.
    assert!((tight.title - rhythm::CONTROL) / 2.0 >= 7.0, "a control keeps 7 above and below it: {}", tight.title);
    assert!(tight.title > PANE_HEAD_COMPACT.height, "the row is taller than the head it holds");
    for number in [roomy.strip.row, roomy.strip.chip, roomy.title, roomy.foot.row, roomy.foot.chip, roomy.foot_lead, tight.strip.row, tight.strip.chip, tight.foot_lead] {
        assert_eq!(number.fract(), 0.0, "whole points, so that an edge stays sharp: {number}");
    }
}

#[test]
fn a_chip_stands_in_the_middle_of_its_row_with_the_same_air_above_and_below_it() {
    // The room above a chip and below it is half of what the chip leaves: 6 along the top, 4 in the compact look, 8 at the foot in both.
    for (place, row, air) in [
        ("strip, comfortable", TOP_ROW_COMFORTABLE.strip, 6.0),
        ("strip, compact", TOP_ROW_COMPACT.strip, 4.0),
        ("foot, comfortable", TOP_ROW_COMFORTABLE.foot, 8.0),
        ("foot, compact", TOP_ROW_COMPACT.foot, 8.0),
    ] {
        assert_eq!((row.row - row.chip) / 2.0, air, "{place}: a chip of {} in a row of {}", row.chip, row.row);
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
