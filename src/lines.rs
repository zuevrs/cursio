//! Lines as the program wrote them.
//!
//! The grid breaks a long line into rows when it reaches the right edge and
//! marks the row it broke. Searching and finding links need the line whole,
//! or text that happens to cross the edge would be missed.

use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions as _;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::Term;
use alacritty_terminal::term::cell::Flags;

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
                ch: if cell.c.is_control() { ' ' } else { cell.c },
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
    use alacritty_terminal::grid::Dimensions;
    use alacritty_terminal::term::{Config, Term};
    use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

    pub struct Quiet;
    impl EventListener for Quiet {}

    struct Size(usize, usize);
    impl Dimensions for Size {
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
