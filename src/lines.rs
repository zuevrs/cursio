//! Lines as the program wrote them.
//!
//! The grid breaks a long line into rows when it reaches the right edge and
//! marks the row it broke. Searching and finding links need the line whole,
//! or text that happens to cross the edge would be missed.

use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions as _;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::Term;
use alacritty_terminal::term::cell::{Cell, Flags};

/// One character of a logical line and the cells it covers: one, or two for a
/// wide character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glyph {
    pub ch: char,
    pub first: Point,
    pub last: Point,
}

/// The rows of one logical line, as characters.
#[derive(Default)]
pub struct Logical {
    pub glyphs: Vec<Glyph>,
}

impl Logical {
    pub fn clear(&mut self) {
        self.glyphs.clear();
    }

    pub fn chars(&self) -> Vec<char> {
        self.glyphs.iter().map(|glyph| glyph.ch).collect()
    }

    /// Which character covers this cell.
    pub fn index_of(&self, point: Point) -> Option<usize> {
        let at = self.glyphs.partition_point(|glyph| glyph.last < point);
        self.glyphs
            .get(at)
            .filter(|glyph| glyph.first <= point)
            .map(|_| at)
    }
}

/// Reads the logical line that begins at row `first` into `out` and returns
/// the row after its last one.
pub fn read_line<T: EventListener>(term: &Term<T>, first: Line, out: &mut Logical) -> Line {
    let grid = term.grid();
    let bottom = grid.bottommost_line();
    let columns = grid.columns();
    if columns == 0 {
        return Line(first.0 + 1);
    }
    let mut line = first;
    loop {
        let row = &grid[line];
        for column in 0..columns {
            let cell = &row[Column(column)];
            if cell
                .flags
                .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
            {
                continue;
            }
            let first = Point::new(line, Column(column));
            let last = if cell.flags.contains(Flags::WIDE_CHAR) && column + 1 < columns {
                Point::new(line, Column(column + 1))
            } else {
                first
            };
            out.glyphs.push(Glyph {
                ch: shown_by(cell),
                first,
                last,
            });
        }
        let wrapped = row[Column(columns - 1)].flags.contains(Flags::WRAPLINE);
        line = Line(line.0 + 1);
        if !wrapped || line > bottom {
            return line;
        }
    }
}

/// The most marks that a letter is put together with: what makes one letter of a base has two at the most (a Vietnamese vowel, a Korean syllable), and a cell that a program has loaded
/// with more is no letter, whatever it costs to say so.
const MOST_MARKS: usize = 4;

/// The one character that a cell stands for in a line: its own (a blank for the mark that a tab leaves), or the one letter that it makes with the marks laid on it. A name that a zip or an
/// older disk keeps in parts is printed as `и` and a breve, and the terminal holds the mark in the cell of the letter; the path read out of the line is looked for on the disk by the letter
/// that a person types (`й`), so the line says that. Marks that make no one letter (an emoji and its selector) are left in the cell, as they always were.
fn shown_by(cell: &Cell) -> char {
    let base = if cell.c.is_control() { ' ' } else { cell.c };
    let Some(marks) = cell.zerowidth().filter(|marks| (1..=MOST_MARKS).contains(&marks.len())) else { return base };
    let mut parts = String::with_capacity(base.len_utf8() + 4 * marks.len());
    parts.push(base);
    parts.extend(marks);
    let composed = crate::fold::form(&parts);
    let mut whole = composed.chars();
    match (whole.next(), whole.next()) {
        (Some(one), None) => one,
        _ => base,
    }
}

/// The first row of the logical line that row `line` belongs to.
pub fn line_start<T: EventListener>(term: &Term<T>, mut line: Line) -> Line {
    let grid = term.grid();
    let columns = grid.columns();
    if columns == 0 {
        return line;
    }
    let top = grid.topmost_line();
    let last = Column(columns - 1);
    while line > top && grid[Line(line.0 - 1)][last].flags.contains(Flags::WRAPLINE) {
        line = Line(line.0 - 1);
    }
    line
}

/// Test helpers shared by the modules that read lines.
#[cfg(test)]
pub mod testing {
    use alacritty_terminal::event::EventListener;
    use alacritty_terminal::term::{Config, Term};
    use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
    use crate::testkit::term::Size;

    pub struct Quiet;
    impl EventListener for Quiet {}

    pub fn terminal(columns: usize, rows: usize) -> Term<Quiet> {
        let config = Config {
            scrolling_history: 1000,
            ..Config::default()
        };
        Term::new(config, &Size(columns, rows), Quiet)
    }

    pub fn feed(term: &mut Term<Quiet>, text: &str) {
        Processor::<StdSyncHandler>::new().advance(term, text.as_bytes());
    }
}

#[cfg(test)]
mod marks_tests;

#[cfg(test)]
mod tests {
    use super::testing::{feed, terminal};
    use super::*;

    #[test]
    fn rows_that_wrapped_are_one_line() {
        let mut term = terminal(10, 4);
        feed(&mut term, "0123456789abcdef\r\nnext");
        let mut logical = Logical::default();
        let after = read_line(&term, Line(0), &mut logical);
        assert_eq!(after, Line(2));
        let text: String = logical.chars().into_iter().collect();
        assert!(text.starts_with("0123456789abcdef"), "{text:?}");
        assert_eq!(logical.glyphs[10].first, Point::new(Line(1), Column(0)));

        // From the second row, the start is the first one.
        assert_eq!(line_start(&term, Line(1)), Line(0));
        assert_eq!(line_start(&term, Line(2)), Line(2));
    }

    #[test]
    fn the_mark_a_tab_leaves_reads_as_a_blank_and_the_columns_keep_their_cells() {
        // `ls` pads its columns with tabs: the terminal keeps a tab in the
        // first cell it moved over, and leaves the others empty.
        let mut term = terminal(40, 2);
        feed(&mut term, "ab\tcd\tef\r\n");
        let mut logical = Logical::default();
        read_line(&term, Line(0), &mut logical);
        assert!(logical.chars().iter().all(|ch| !ch.is_control()), "{:?}", logical.chars());
        let at = |ch: char| logical.glyphs.iter().find(|glyph| glyph.ch == ch).map(|glyph| glyph.first.column.0);
        assert_eq!((at('a'), at('c'), at('e')), (Some(0), Some(8), Some(16)));
    }

    #[test]
    fn wide_characters_cover_two_cells_and_count_once() {
        let mut term = terminal(10, 2);
        feed(&mut term, "a世b");
        let mut logical = Logical::default();
        read_line(&term, Line(0), &mut logical);
        let glyphs = &logical.glyphs;
        assert_eq!(glyphs[0].ch, 'a');
        assert_eq!(glyphs[1].ch, '世');
        assert_eq!(glyphs[1].first.column, Column(1));
        assert_eq!(glyphs[1].last.column, Column(2));
        assert_eq!(glyphs[2].ch, 'b');
        assert_eq!(glyphs[2].first.column, Column(3));
        // Either cell of the wide character finds it.
        assert_eq!(logical.index_of(Point::new(Line(0), Column(2))), Some(1));
        assert_eq!(logical.index_of(Point::new(Line(0), Column(1))), Some(1));
        assert_eq!(logical.index_of(Point::new(Line(0), Column(3))), Some(2));
    }
}
