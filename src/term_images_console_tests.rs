//! Where the cursor is after a picture on Windows (A875 item 4). A terminal that shows pictures moves the cursor past one, down by the rows that it covers less one and
//! right by the columns (b569, `session_image_cursor_tests`). On Windows a console host sits between the program and the pane, keeps a screen of its own, and does not know
//! that a picture took columns: its cursor stays in the column where the picture began, so for the line that follows it sends a line feed and no carriage return. Looked
//! at in an offscreen window (an iTerm2 picture printed by a program in a pane of `cmd`), the line after a picture began at the picture's right edge. The pane's cursor
//! stays in that column there; the rows are the same everywhere.

use super::*;
use alacritty_terminal::event::VoidListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::{Osc52, Term};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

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

/// A pane whose window has said that a cell is 8 by 16 points: the emulator, and the parser of the program's pictures in front of it.
struct Pane {
    term: Term<VoidListener>,
    processor: Processor<StdSyncHandler>,
    taps: crate::osc::Taps,
    images: ImageStore,
    apc: ApcParser,
}

impl Pane {
    fn new(columns: usize, lines: usize) -> Pane {
        let mut apc = ApcParser::default();
        apc.set_cell(8.0, 16.0);
        Pane {
            term: Term::new(crate::osc::emulator(100, Osc52::OnlyCopy), &Size(columns, lines), VoidListener),
            processor: Processor::<StdSyncHandler>::new(),
            taps: crate::osc::Taps::default(),
            images: ImageStore::new(),
            apc,
        }
    }

    fn feed(&mut self, bytes: &[u8]) {
        self.apc.advance(&mut self.processor, &mut self.term, &mut self.taps, &mut self.images, bytes);
    }

    /// The line and the column of the cursor.
    fn cursor(&self) -> (i32, usize) {
        let point = self.term.grid().cursor.point;
        (point.line.0, point.column.0)
    }

    fn letter(&self, line: i32, column: usize) -> char {
        self.term.grid()[Line(line)][Column(column)].c
    }
}

/// A picture of 80 by 80 points, a PNG, as the text that a program puts in the sequence.
fn picture() -> String {
    crate::mcp::base64(&encode_uncompressed_png(80, 80, 6, &vec![200u8; 80 * 80 * 4]).unwrap())
}

fn kitty() -> Vec<u8> {
    format!("\x1b_Ga=T,f=100,t=d,c=12,r=5;{}\x1b\\", picture()).into_bytes()
}

fn iterm() -> Vec<u8> {
    format!("\x1b]1337;File=inline=1;width=12;height=5:{}\x07", picture()).into_bytes()
}

#[test]
fn a_picture_moves_the_cursor_down_by_its_rows_and_right_by_its_columns_but_on_windows_not_right_where_the_console_host_does_not_know_them() {
    // The columns that the cursor is past the picture's own: twelve everywhere, none on Windows.
    let right = if cfg!(windows) { 0 } else { 12 };
    for (name, picture) in [("iTerm2", iterm()), ("kitty", kitty())] {
        let mut pane = Pane::new(40, 20);
        pane.feed(b"one\r\ntwo\r\n");
        assert_eq!(pane.cursor(), (2, 0), "{name}");
        pane.feed(&picture);
        assert_eq!(pane.cursor(), (6, right), "{name}: five rows from the third line end on the seventh, and the cursor is past the columns where this system says so");
        // What the console host says for the line that follows when it believes the cursor to be in column 0 already: a line feed, and the text.
        pane.feed(b"\nafter");
        assert_eq!((pane.letter(7, right), pane.letter(7, right + 4)), ('a', 'r'), "{name}: the line after the picture begins in column {right}");
        assert_eq!(pane.cursor(), (7, right + 5), "{name}");
        assert_eq!((pane.images.placements()[0].line, pane.images.placements()[0].col), (2, 0), "{name}: the picture itself stays where it began");
    }
}

#[test]
fn a_picture_printed_at_a_column_leaves_the_cursor_in_that_column_on_windows_and_past_the_picture_elsewhere() {
    let mut pane = Pane::new(40, 20);
    pane.feed(b"ab");
    pane.feed(&iterm());
    let right = if cfg!(windows) { 2 } else { 14 };
    assert_eq!(pane.cursor(), (4, right), "a picture that began in column 2 and covers twelve");
}
