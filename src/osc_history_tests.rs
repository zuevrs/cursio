//! What the history of a terminal may hold for the width of its pane (`osc::rows_kept`, `osc::fit_history`): the rows that a person asked for, or fewer when the rows of that width cost more
//! than the ceiling, and the files of the saved history, which keep the limits that they have. The terminals here are small and the ceilings are small, so that a limit is reached by a few
//! lines and not by gigabytes; the real ceiling is read off the table.

use super::*;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

struct Cells(usize, usize);

impl Dimensions for Cells {
    fn total_lines(&self) -> usize {
        self.1
    }

    fn screen_lines(&self) -> usize {
        self.1
    }

    fn columns(&self) -> usize {
        self.0
    }
}

struct Quiet;

impl EventListener for Quiet {}

/// A ceiling that a table can be read off: with a cell of 24 bytes, a row of 10 columns costs 240 and a row of 100 costs 2,400.
const SMALL: usize = 24_000;

/// A terminal `columns` wide and 5 rows high that keeps what `SMALL` allows of `wanted` rows, as the server makes one (`rows_within` before `Term::new`).
fn terminal(wanted: usize, columns: usize) -> (Term<Quiet>, Processor<StdSyncHandler>) {
    let term = Term::new(emulator(rows_within(SMALL, wanted, columns), Osc52::CopyPaste), &Cells(columns, 5), Quiet);
    (term, Processor::new())
}

/// `lines` short lines of output.
fn print(term: &mut Term<Quiet>, parser: &mut Processor<StdSyncHandler>, lines: usize) {
    for n in 0..lines {
        parser.advance(term, format!("line {n}\r\n").as_bytes());
    }
}

/// The pane is made `columns` wide as the server and the window make it: the history is fitted to the new width first, and the rows are wrapped again after.
fn make_wide(term: &mut Term<Quiet>, wanted: usize, columns: usize) {
    with_ceiling(SMALL, || fit_history(term, wanted, columns));
    term.resize(Cells(columns, 5));
}

#[test]
fn a_terminal_keeps_the_rows_that_were_asked_for_or_the_rows_that_its_width_can_afford() {
    // (rows asked for, columns, rows kept) at a ceiling of 24,000 bytes: 24,000 / (columns x 24), or the rows asked for when they are fewer.
    let table = [
        (1000, 10, 100),
        (1000, 20, 50),
        (1000, 40, 25),
        (1000, 100, 10),
        (1000, 1000, 1),
        (1000, 1001, 0),
        (30, 10, 30),
        (100, 10, 100),
        (101, 10, 100),
        (0, 10, 0),
        // A width of none is a width of one, and does not divide by it.
        (5000, 0, 1000),
    ];
    for (wanted, columns, kept) in table {
        assert_eq!(rows_within(SMALL, wanted, columns), kept, "{wanted} rows at {columns} columns");
    }
    // A cell is 24 bytes, which is the number that the ceiling is divided by.
    assert_eq!(CELL_BYTES, 24);
}

#[test]
fn the_default_setting_is_kept_whole_at_any_width_and_the_largest_one_is_cut_only_for_a_wide_pane() {
    // (rows asked for, columns, rows kept) at the ceiling that a terminal has.
    let table = [
        (10_000, 80, 10_000),
        (10_000, 200, 10_000),
        (10_000, 500, 10_000),
        (10_000, 1118, 10_000),
        (100_000, 80, 100_000),
        (100_000, 111, 100_000),
        (100_000, 165, 67_786),
        (100_000, 200, 55_924),
        (100_000, 400, 27_962),
        (100_000, 1000, 11_184),
    ];
    for (wanted, columns, kept) in table {
        assert_eq!(rows_kept(wanted, columns), kept, "{wanted} rows at {columns} columns");
    }
}

#[test]
fn the_cells_of_a_history_never_take_more_than_the_ceiling_and_never_more_rows_than_were_asked_for() {
    for wanted in [0, 1, 100, 10_000, 100_000] {
        let mut before = usize::MAX;
        for columns in 0..=3000 {
            let kept = rows_kept(wanted, columns);
            assert!(kept <= wanted, "{kept} rows of {wanted} at {columns} columns");
            assert!(kept * columns.max(1) * CELL_BYTES <= HISTORY_BYTES, "{kept} rows at {columns} columns take {} bytes", kept * columns * CELL_BYTES);
            assert!(kept <= before, "a wider pane keeps no more rows than a narrower one: {columns} columns");
            before = kept;
        }
    }
}

#[test]
fn a_terminal_made_wider_keeps_fewer_rows_and_made_narrower_keeps_as_many_as_it_may_again() {
    let (mut term, mut parser) = terminal(1000, 20);
    print(&mut term, &mut parser, 200);
    assert_eq!(term.history_size(), 50, "at 20 columns the ceiling holds 50 rows");

    // Wider: the rows that are over are let go of before the others are wrapped again, and the history goes on at the new number.
    make_wide(&mut term, 1000, 40);
    assert_eq!(term.history_size(), 25, "at 40 columns it holds 25");
    print(&mut term, &mut parser, 200);
    assert_eq!(term.history_size(), 25);

    // Narrower: the number is let grow, and what was let go of is not asked back.
    make_wide(&mut term, 1000, 20);
    assert_eq!(term.history_size(), 25, "the rows that were let go of are gone");
    print(&mut term, &mut parser, 200);
    assert_eq!(term.history_size(), 50, "and the history grows to what 20 columns hold");
}

#[test]
fn a_terminal_that_is_made_taller_and_not_wider_is_left_as_it_is() {
    let (mut term, mut parser) = terminal(1000, 20);
    print(&mut term, &mut parser, 200);
    with_ceiling(SMALL, || fit_history(&mut term, 1000, 20));
    assert_eq!(term.history_size(), 50);
    term.resize(Cells(20, 9));
    print(&mut term, &mut parser, 200);
    assert_eq!(term.history_size(), 50);
}

#[test]
fn a_terminal_on_the_alternate_screen_is_not_given_a_history_by_a_new_width() {
    let (mut term, mut parser) = terminal(1000, 20);
    parser.advance(&mut term, b"\x1b[?1049h");
    assert!(term.mode().contains(TermMode::ALT_SCREEN));
    make_wide(&mut term, 1000, 40);
    print(&mut term, &mut parser, 200);
    assert_eq!(term.history_size(), 0, "a program that draws its screen keeps no lines scrolled off it");
}

#[test]
fn the_files_of_the_saved_history_keep_their_own_limits() {
    // What is saved is read off the history that is kept, and what the files may hold is not the cap of a terminal: the last 5,000 rows of a pane, 32 MiB a file and 200 MiB for all of them.
    assert_eq!(crate::scrollsave::DEFAULT_LINES, 5_000);
    assert_eq!(crate::scrollsave::MOST_LINES, 100_000);
    assert_eq!(crate::scrollsave::FILE_CAP, 32 * 1024 * 1024);
    assert_eq!(crate::scrollsave::TOTAL_CAP, 200 * 1024 * 1024);
}
