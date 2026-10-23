//! Text that an input method is composing, laid out on the grid where the program's cursor is.
//!
//! What is composed is not the program's yet: it is drawn over the grid and never put in it, and none of it is sent
//! until the input method commits it. It runs on from the cursor as typed text would, wrapping at the right edge, with
//! a wide character taking two cells. The drawing and the answer to "where is this part of it?" (which is where the
//! input method puts its candidate window) are worked out here from the same place, so that they agree.

use std::ops::Range;
use unicode_width::UnicodeWidthChar;

/// Where the composition begins: where the next character of the program would be put. A cursor that has just filled
/// its row waits at the last column to wrap, and what comes next goes to the start of the row below.
pub fn begins_at(cursor: (usize, usize), wrap_pending: bool) -> (usize, usize) {
    if wrap_pending { (cursor.0 + 1, 0) } else { cursor }
}

/// A character of the composition, and the cells it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed {
    pub row: usize,
    pub col: usize,
    /// 2 for a wide character, 0 for a mark that sits on the one before it, else 1.
    pub cells: usize,
    /// Where it begins in the text, in UTF-16 units, which is what the input method counts in.
    pub at: usize,
    /// How many units it takes.
    pub units: usize,
}

/// One row of the composition, ready to be shaped: where it starts, and its text with a blank after each wide
/// character, as the cells of a row have it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub row: usize,
    pub col: usize,
    pub text: String,
    pub cells: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Laid {
    pub placed: Vec<Placed>,
    pub pieces: Vec<Piece>,
    /// Where the unit after the last one would be: the end of what is composed.
    pub end: (usize, usize),
}

/// Lays `text` out from `from` on a grid of `rows` by `cols`. What runs past the last row is not cut: the whole of it
/// is moved up, so that the end of what is being typed stays in sight (and what was under it is hidden, not changed).
pub fn lay_out(text: &str, from: (usize, usize), rows: usize, cols: usize) -> Laid {
    let (rows, cols) = (rows.max(1), cols.max(2));
    let (mut row, mut col) = from;
    if col >= cols {
        row += col / cols;
        col %= cols;
    }
    let mut placed: Vec<Placed> = Vec::new();
    let mut unit = 0;
    for ch in text.chars() {
        let units = ch.len_utf16();
        let mut cells = ch.width().unwrap_or(1);
        if cells == 0 && placed.is_empty() {
            cells = 1;
        }
        if cells == 0 {
            // A mark sits on the character before it.
            let before = placed.last().copied().expect("a mark follows a character");
            placed.push(Placed { row: before.row, col: before.col, cells: 0, at: unit, units });
        } else {
            if col + cells > cols {
                row += 1;
                col = 0;
            }
            placed.push(Placed { row, col, cells, at: unit, units });
            col += cells;
        }
        unit += units;
    }
    // The end is at the start of the next row when this one is full.
    let mut end = (row, col);
    if end.1 >= cols {
        end = (end.0 + 1, 0);
    }
    // Moved up as far as it takes for the last row to be on the screen; what would be above the first row is let go of.
    let last = placed.last().map_or(end.0, |p| p.row).max(end.0);
    let up = last.saturating_sub(rows - 1);
    let mut dropped = 0;
    if up > 0 {
        dropped = placed.iter().take_while(|p| p.row < up).count();
        placed.drain(..dropped);
        for p in &mut placed {
            p.row -= up;
        }
        end.0 = end.0.saturating_sub(up);
    }
    // Rows of text, joined from the characters that sit on them.
    let mut pieces: Vec<Piece> = Vec::new();
    for (p, ch) in placed.iter().zip(text.chars().skip(dropped)) {
        match pieces.last_mut() {
            Some(piece) if piece.row == p.row => {
                piece.text.push(ch);
                if p.cells == 2 {
                    piece.text.push(' ');
                }
                piece.cells += p.cells;
            }
            _ => {
                let mut piece = Piece { row: p.row, col: p.col, text: String::from(ch), cells: p.cells };
                if p.cells == 2 {
                    piece.text.push(' ');
                }
                pieces.push(piece);
            }
        }
    }
    Laid { placed, pieces, end }
}

/// The cells that the units `range` of the composed text cover: the row, the column and the width in cells on that
/// row (at least one). A range that is empty, or begins at the end, is the place where the next character would be.
pub fn cells_of(laid: &Laid, range: Range<usize>) -> (usize, usize, usize) {
    // The first character that has any of the range in it (a mark has no cell of its own to be asked for).
    let Some(first) = laid.placed.iter().find(|p| p.cells > 0 && p.at + p.units > range.start) else {
        return (laid.end.0, laid.end.1, 1);
    };
    let stop = range.end.max(first.at + 1);
    let cells: usize =
        laid.placed.iter().filter(|p| p.row == first.row && p.at >= first.at && p.at < stop).map(|p| p.cells).sum();
    (first.row, first.col, cells.max(1))
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn composed_text_begins_at_the_cursor_and_at_the_next_row_when_the_cursor_waits_to_wrap() {
        assert_eq!(begins_at((3, 7), false), (3, 7));
        assert_eq!(begins_at((3, 79), true), (4, 0));
    }

    #[test]
    fn it_runs_on_from_the_cursor_and_wraps_at_the_edge() {
        // 6 columns: "abcd" from column 3 fills the row to its end and goes on below.
        let laid = lay_out("abcd", (0, 3), 4, 6);
        let at: Vec<(usize, usize)> = laid.placed.iter().map(|p| (p.row, p.col)).collect();
        assert_eq!(at, vec![(0, 3), (0, 4), (0, 5), (1, 0)]);
        assert_eq!(laid.pieces.len(), 2);
        assert_eq!((laid.pieces[0].row, laid.pieces[0].col, laid.pieces[0].text.as_str()), (0, 3, "abc"));
        assert_eq!((laid.pieces[1].row, laid.pieces[1].col, laid.pieces[1].text.as_str()), (1, 0, "d"));
        assert_eq!(laid.end, (1, 1));
    }

    #[test]
    fn a_full_row_ends_at_the_start_of_the_next_one() {
        let laid = lay_out("abc", (2, 3), 6, 6);
        assert_eq!(laid.end, (3, 0));
    }

    #[test]
    fn a_wide_character_takes_two_cells_and_does_not_straddle_the_edge() {
        // Columns 0..5: two wide characters from column 3 do not fit on the row: the first moves down whole.
        let laid = lay_out("\u{4e16}\u{754c}", (0, 4), 4, 6);
        let at: Vec<(usize, usize, usize)> = laid.placed.iter().map(|p| (p.row, p.col, p.cells)).collect();
        assert_eq!(at, vec![(0, 4, 2), (1, 0, 2)]);
        // A blank follows each, as the grid has one.
        assert_eq!(laid.pieces[0].text, "\u{4e16} ");
        assert_eq!(laid.pieces[0].cells, 2);
        // A wide one that has one cell left goes to the next row, and not half on this one.
        let laid = lay_out("\u{4e16}", (0, 5), 4, 6);
        assert_eq!((laid.placed[0].row, laid.placed[0].col), (1, 0));
    }

    #[test]
    fn a_mark_sits_on_the_character_before_it_and_takes_no_cell() {
        let laid = lay_out("e\u{301}x", (0, 0), 2, 10);
        let at: Vec<(usize, usize, usize)> = laid.placed.iter().map(|p| (p.row, p.col, p.cells)).collect();
        assert_eq!(at, vec![(0, 0, 1), (0, 0, 0), (0, 1, 1)]);
        assert_eq!(laid.pieces[0].cells, 2);
        assert_eq!(laid.end, (0, 2));
    }

    #[test]
    fn what_runs_past_the_last_row_is_moved_up_and_not_cut() {
        // Two rows of 4 columns, the cursor in the last row: eight more characters need two rows more.
        let laid = lay_out("abcdefgh", (1, 2), 2, 4);
        let rows: Vec<usize> = laid.pieces.iter().map(|p| p.row).collect();
        assert_eq!(*rows.last().unwrap(), 1, "the end of it is on the last row");
        assert!(rows.windows(2).all(|pair| pair[0] <= pair[1]));
        // Nothing is placed above the first row: what does not fit up there is let go of.
        assert!(laid.placed.iter().all(|p| p.row <= 1));
        assert!(laid.pieces.iter().all(|p| p.col + p.cells <= 4), "scrolled-off rows must not be merged onto row 0 past the right edge");
        assert_eq!(laid.pieces[0].text, "cdef");
        assert_eq!(laid.pieces[1].text, "gh");
    }

    #[test]
    fn the_input_method_is_told_the_cell_of_the_unit_it_asks_about() {
        // "a", a wide one, "b" from column 4 on rows of 6: a at 4, the wide one wraps to the next row, b follows it.
        let laid = lay_out("a\u{4e16}b", (0, 4), 4, 6);
        assert_eq!(cells_of(&laid, 0..1), (0, 4, 1));
        assert_eq!(cells_of(&laid, 1..2), (1, 0, 2));
        // The range of two units: the wide one and b, on the row where the first begins.
        assert_eq!(cells_of(&laid, 1..3), (1, 0, 3));
        // An empty range, and one at the end, are where the next character goes.
        assert_eq!(cells_of(&laid, 3..3), (1, 3, 1));
        assert_eq!(cells_of(&laid, 9..9), (1, 3, 1));
    }

    #[test]
    fn units_are_counted_as_the_input_method_counts_them() {
        // A character outside the first plane is two units.
        let laid = lay_out("\u{1f600}x", (0, 0), 2, 10);
        assert_eq!(laid.placed[0].units, 2);
        assert_eq!(laid.placed[1].at, 2);
        assert_eq!(cells_of(&laid, 2..3), (0, 2, 1));
    }
}
