//! The screen that Hermes Agent draws BEFORE its box, on its first start in a data root that is new (SEEN on 2026-12-11, one real start with no account and no model asked, kept row by row for 150 seconds; the
//! screen at the end of them is `real_screens/hermes-1.0.0_110_first_start.txt`): the launcher says that it is preparing the dependencies of the data root, then `Preparing the isolated Hermes runtime…`, and a
//! row for each step, one of them redrawn every two or three seconds while the packages come. No box, no `❯` row and no prompt stands on it for two minutes and more (the run of 2026-12-09 needed 114 seconds, this one
//! was still there after 150). A reader that took it for the box would hand a Thread words that nobody typed, or call a pane that is not ready a prompt (`screen_prompt_match` of a pane's explain); a check that
//! asks for the prompt before the setup is over finds none, and that is the reading being right (b5655).
//!
//! The Thread has its own state for this wait and takes it from what the program prints on its error output, not from a screen: the header row of this screen is the line that its seconds are counted from
//! (`says_it_is_preparing`, `acp::tests::slow_first_start`).

use super::hermes;
use crate::vendors::draft_frame::{Cursor, Held, look_at, prompt_row, read_at};
use crate::vendors::real_screens_tests::screens_of;

/// What the pane held after 150 seconds of that first start, row for row; the blank rows at its foot were not kept.
const SETUP: &str = include_str!("../real_screens/hermes-1.0.0_110_first_start.txt");
/// How wide the pane was.
const COLUMNS: usize = 110;

#[test]
fn the_setup_screen_is_no_box_and_no_prompt_wherever_the_cursor_stood() {
    let frame = hermes().draft_frame.expect("a card with a frame");
    assert_eq!(look_at(frame, SETUP, COLUMNS, None), Held::Unknown);
    assert_eq!(prompt_row(SETUP, COLUMNS), None, "the row that a diagnostic calls a prompt stays empty");
    // The cursor of that pane was not kept, so every place that it could have stood in is tried: each column of each row of the screen, and of the rows under it.
    let rows = SETUP.lines().count();
    for row in 0..rows + 4 {
        for column in 0..COLUMNS {
            let cursor = Some(Cursor { column, row });
            assert_eq!(look_at(frame, SETUP, COLUMNS, cursor), Held::Unknown, "cursor at row {row}, column {column}");
            assert_eq!(read_at(frame, SETUP, COLUMNS, cursor), None, "cursor at row {row}, column {column}");
        }
    }
}

#[test]
fn the_reader_that_finds_nothing_on_the_setup_screen_finds_the_empty_box_that_comes_after_it() {
    let frame = hermes().draft_frame.expect("a card with a frame");
    let empty = screens_of("hermes").find(|screen| screen.state == "empty" && screen.columns == COLUMNS).expect("the empty box of Hermes Agent at 110 columns");
    // The place of the cursor in the empty box says nothing for the screen of the setup: it is not at its box wherever the cursor is.
    assert_eq!(look_at(frame, empty.text, COLUMNS, empty.cursor()), Held::Nothing);
    assert_eq!(look_at(frame, SETUP, COLUMNS, empty.cursor()), Held::Unknown);
}

#[test]
fn the_first_row_that_the_launcher_prints_is_the_line_that_the_card_counts_the_seconds_from() {
    let rows: Vec<&str> = SETUP.lines().collect();
    let says = |row: &str| hermes().acp_quirks.says_it_is_preparing(row);
    assert!(!says(rows[0]), "the shell's own row: {:?}", rows[0]);
    assert!(says(rows[1]), "the header of the setup: {:?}", rows[1]);
}
