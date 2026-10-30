//! A combining mark that is written after a tab, a wide letter, a blank, at the start of a line and at the end of one (b466; Tern's class
//! "wide-and-combining-text": its notes mend a mark that went to the wrong cell, or none, in each of these). The terminal model is fed as the window and the
//! server feed it (`osc::advance`, no pty and no window) and the cells are read: which cell holds the mark, and what the cells round it hold.
//!
//! The grid is `alacritty_terminal`'s and a mark is put where it puts it: a mark belongs to the cell BEFORE the cursor (a letter or a blank), or to the
//! letter of a wide pair, never to its spacer. Where the emulator goes wrong that is not Cursio's to mend, so each test pins what it does today and says so
//! over the line, and a new version of it that mends it breaks the pin on purpose.

use crate::osc::{self, Taps};
use alacritty_terminal::event::{Event as PtyEvent, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::{Osc52, Term};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

struct Size {
    columns: usize,
    lines: usize,
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.lines
    }
    fn screen_lines(&self) -> usize {
        self.lines
    }
    fn columns(&self) -> usize {
        self.columns
    }
}

/// The emulator's replies are of no interest here.
#[derive(Clone)]
struct Quiet;

impl EventListener for Quiet {
    fn send_event(&self, _: PtyEvent) {}
}

/// A pane of `columns` columns and four lines that was given `text`.
fn fed(columns: usize, text: &str) -> Term<Quiet> {
    let mut term = Term::new(osc::emulator(100, Osc52::Disabled), &Size { columns, lines: 4 }, Quiet);
    let (mut parser, mut taps) = (Processor::<StdSyncHandler>::new(), Taps::default());
    osc::advance(&mut parser, &mut term, &mut taps, None, text.as_bytes());
    term
}

/// What the cell holds: its letter and the marks that were put with it.
fn cell(term: &Term<Quiet>, line: i32, column: usize) -> (char, Vec<char>) {
    let cell = &term.grid()[Line(line)][Column(column)];
    (cell.c, cell.zerowidth().map(<[char]>::to_vec).unwrap_or_default())
}

/// Where the cursor is: line and column.
fn cursor(term: &Term<Quiet>) -> (i32, usize) {
    let at = term.grid().cursor.point;
    (at.line.0, at.column.0)
}

const ACUTE: char = '\u{301}';

#[test]
fn a_combining_mark_after_a_tab_is_kept_on_the_cell_before_the_cursor_and_nothing_round_it_is_touched() {
    // The tab takes the cursor from column 1 to the stop at column 8; the mark that comes next is put with the cell before the cursor (column 7), and the
    // letter after it is at column 8 with no mark.
    let term = fed(40, "a\t\u{301}b");
    assert_eq!(cell(&term, 0, 0), ('a', vec![]), "the letter before the tab");
    assert_eq!(cell(&term, 0, 7), (' ', vec![ACUTE]), "the mark is on the blank before the cursor: the grid kept it");
    assert_eq!(cell(&term, 0, 8), ('b', vec![]), "the letter after is plain and where it was");
    assert_eq!(cursor(&term), (0, 9), "the mark took no column");
    for column in 1..7 {
        assert_eq!(cell(&term, 0, column).1, Vec::<char>::new(), "no mark on the blank at column {column}");
    }
}

#[test]
fn a_combining_mark_after_a_letter_a_blank_and_a_wide_letter_is_kept_with_that_cell() {
    let letter = fed(40, "e\u{301}x");
    assert_eq!(cell(&letter, 0, 0), ('e', vec![ACUTE]), "after a letter");
    assert_eq!(cell(&letter, 0, 1), ('x', vec![]));
    let blank = fed(40, " \u{301}x");
    assert_eq!(cell(&blank, 0, 0), (' ', vec![ACUTE]), "after a blank");
    assert_eq!(cursor(&blank), (0, 2));
    // A wide letter takes two cells; the mark is the letter's and not its spacer's.
    let wide = fed(40, "\u{4f60}\u{301}x");
    assert_eq!(cell(&wide, 0, 0), ('\u{4f60}', vec![ACUTE]), "after a wide letter: on the letter");
    assert_eq!(cell(&wide, 0, 1).1, Vec::<char>::new(), "and not on its spacer");
    assert_eq!(cell(&wide, 0, 2), ('x', vec![]), "the letter after the pair");
    assert_eq!(cursor(&wide), (0, 3));
}

#[test]
fn a_combining_mark_at_the_start_of_a_line_and_at_the_end_of_one_is_kept_and_the_cursor_does_not_move() {
    // At the start of the first line there is no cell before the cursor: the mark goes to the cell at column 0 and the cursor stays where it is. A letter
    // that is written there next takes the cell whole and the mark goes with the cell's old contents, as it does in any terminal.
    let start = fed(10, "\u{301}");
    assert_eq!(cell(&start, 0, 0), (' ', vec![ACUTE]), "at the start of a line: the first cell has it");
    assert_eq!(cursor(&start), (0, 0), "the mark itself took no column");
    let then_a_letter = fed(10, "\u{301}x");
    assert_eq!(cell(&then_a_letter, 0, 0), ('x', vec![]), "a letter written over the cell takes it whole");
    // At the end of a line the cursor waits to wrap: the mark is the last letter's and the line does not wrap for it.
    let end = fed(10, "0123456789\u{301}");
    assert_eq!(cell(&end, 0, 9), ('9', vec![ACUTE]), "at the end of a line: the last letter has it");
    assert_eq!(cursor(&end), (0, 9), "and the cursor waits at the last column");
    assert_eq!(cell(&end, 1, 0).0, ' ', "nothing wrapped to the next line");
}
