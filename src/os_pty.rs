//! The master end of a pane's terminal on Windows, by the names that the rest of the program uses for it, and the words of what is not there yet.
//!
//! On macOS and Linux the master of a pane is a `std::fs::File` (`pty::Spawned::master`), and everything that reads a pane, types into it,
//! resizes it or hangs it up goes through that file and its descriptor. Windows has no such file: a pseudo-console (ConPTY) is made by
//! `CreatePseudoConsole` out of two pipes and is read, written, resized and ended by calls on its own handle. That is `os_conpty`, and
//! `WinPtyHandle` (the master) and `Process` (the shell, which `server::wait_pane` waits for) are its two types under the names that
//! the other files already use. What the part of Windows that is not written yet fails with is worded here, in `not_yet`, so that no file
//! words it differently. What a grid does when its console is resized is here too, in `resize_grid`.
//!
//! On macOS and Linux outside the tests nothing of this file is compiled.

#[cfg(windows)]
pub use crate::os_conpty::{Process, WinPtyHandle};

#[cfg(any(windows, test))]
use alacritty_terminal::event::EventListener;
#[cfg(any(windows, test))]
use alacritty_terminal::grid::Dimensions;
#[cfg(any(windows, test))]
use alacritty_terminal::index::{Column, Line};
#[cfg(any(windows, test))]
use alacritty_terminal::term::Term;
#[cfg(any(windows, test))]
use alacritty_terminal::vte::ansi::Handler;
#[cfg(any(windows, test))]
use std::io;

/// The words of a thing that is not there on Windows yet, from one place so that no file words it differently: what it was, then
/// `is not available on Windows yet`. `what` is in lower case and says what was being done (`hanging up a group of programs`).
#[cfg(any(windows, test))]
pub(crate) fn not_yet(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::Unsupported, format!("{what} is not available on Windows yet"))
}

/// A size in cells, as `Term::resize` is told it.
#[cfg(any(windows, test))]
struct Cells {
    columns: usize,
    rows: usize,
}

#[cfg(any(windows, test))]
impl Dimensions for Cells {
    fn total_lines(&self) -> usize {
        self.rows
    }
    fn screen_lines(&self) -> usize {
        self.rows
    }
    fn columns(&self) -> usize {
        self.columns
    }
}

/// A letter that no program writes, put in the first cell of a screen for the length of one `Term::resize` so that the row it was in is found.
#[cfg(any(windows, test))]
const TOP: char = '\u{10FFFF}';

/// The grid of a pane is given the size that its console is given (the server does it for its grid and each window for its own).
///
/// A console that is resized paints its whole screen again from the first row (`ESC [ H`, then every row of it, each cleared to its end), and a
/// console has no history: it paints the rows it had, from the top, and empty ones below when it is taller. That is what ConPTY of Windows 11 sends
/// after `ResizePseudoConsole` (measured in `os_conpty/display_tests.rs`, with the flags of `CreatePseudoConsole` at 0: the note of `os_conpty` says what is known of the others).
/// `Term::resize` shows lines of the history above the old rows instead, with the cursor moved down by as many, when the screen is made taller or a
/// new width joins lines that were wrapped, and the painting that follows writes over exactly those lines: they were in neither the history nor on
/// the screen after it, a few lines gone at each resize. So the row that was at the top of the screen is found again after `Term::resize` (by a
/// letter put in its first cell, see `TOP`), the rows above it are scrolled back into the history, and the cursor goes up with them: the rows are where
/// the console will paint them. Rows are given before columns, which is the order of `Grid::resize` also, in a call of their own when both change,
/// so that what the first call took from the history is put back before the second joins lines. A screen that has nothing above its top row after
/// the call (it was made smaller, or neither taller nor joining) is as it always was.
#[cfg(any(windows, test))]
pub(crate) fn resize_grid<T: EventListener>(term: &mut Term<T>, columns: usize, rows: usize) {
    let (was_columns, was_rows) = (term.columns(), term.screen_lines());
    if columns != was_columns && rows != was_rows {
        resize_keeping_history(term, Cells { columns: was_columns, rows });
    }
    resize_keeping_history(term, Cells { columns, rows });
}

#[cfg(any(windows, test))]
fn resize_keeping_history<T: EventListener>(term: &mut Term<T>, size: Cells) {
    if (size.columns, size.rows) == (term.columns(), term.screen_lines()) {
        return;
    }
    let letter = std::mem::replace(&mut term.grid_mut()[Line(0)][Column(0)].c, TOP);
    term.resize(size);
    let grid = term.grid_mut();
    // The screen first, from its top; the history after it, from its newest line, in case the row went up into it (with its letter, wherever it is).
    let screen = grid.screen_lines() as i32;
    let found = (0..screen)
        .chain((grid.topmost_line().0..0).rev())
        .find_map(|line| (0..grid.columns()).find(|&column| grid[Line(line)][Column(column)].c == TOP).map(|column| (line, column)));
    let Some((line, column)) = found else { return };
    grid[Line(line)][Column(column)].c = letter;
    if line > 0 {
        let pulled = line as usize;
        term.scroll_up(pulled);
        term.move_up(pulled);
        let saved = &mut term.grid_mut().saved_cursor.point.line;
        *saved = Line((saved.0 - line).max(0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alacritty_terminal::event::VoidListener;
    use alacritty_terminal::term::Osc52;
    use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

    fn said(error: &io::Error) -> String {
        assert_eq!(error.kind(), io::ErrorKind::Unsupported, "{error}");
        error.to_string()
    }

    #[test]
    fn the_words_are_what_was_being_done_and_that_it_is_not_there_yet_on_windows() {
        assert_eq!(said(&not_yet("hanging up a group of programs")), "hanging up a group of programs is not available on Windows yet");
        let line = not_yet("a thing").to_string();
        assert!(line.is_ascii() && !line.contains("os error") && !line.ends_with('.'), "{line}");
    }

    /// What a console holds of what it was given to show: the lines of its screen (the last of them is the one with the cursor in it) and no
    /// history. It shows them cut into rows as wide as it is; made smaller it keeps the rows at the bottom, made larger it has the rows it had.
    /// Told to paint again it gives its rows from the first, whatever its size, which is all that it can.
    struct Console {
        columns: usize,
        rows: usize,
        held: Vec<String>,
    }

    impl Console {
        fn say(&mut self, text: &str) {
            self.held.last_mut().expect("a line").push_str(text);
        }

        fn newline(&mut self) {
            self.held.push(String::new());
            self.fit();
        }

        fn resized(&mut self, columns: usize, rows: usize) {
            (self.columns, self.rows) = (columns, rows);
            self.fit();
        }

        /// The lines it holds, each one cut every `columns` letters (an empty line is a row).
        fn cut(&self) -> Vec<String> {
            let mut rows = Vec::new();
            for line in &self.held {
                let letters: Vec<char> = line.chars().collect();
                if letters.is_empty() {
                    rows.push(String::new());
                }
                rows.extend(letters.chunks(self.columns).map(|row| row.iter().collect::<String>()));
            }
            rows
        }

        /// What does not fit is lost from the top.
        fn fit(&mut self) {
            while self.held.len() > 1 && self.cut().len() > self.rows {
                self.held.remove(0);
            }
        }

        fn paint(&self) -> String {
            let shown = self.cut();
            let mut bytes = String::from("\x1b[?25l\x1b[H");
            for row in 0..self.rows {
                if row > 0 {
                    bytes.push_str("\r\n");
                }
                bytes.push_str(shown.get(row).map_or("", String::as_str));
                bytes.push_str("\x1b[K");
            }
            let cursor = shown.last().map_or(0, |row| row.chars().count());
            bytes.push_str(&format!("\x1b[{};{}H\x1b[?25h", shown.len(), cursor + 1));
            bytes
        }
    }

    /// A grid and a console that are given the same output, as a pane has them.
    struct Pane {
        term: Term<VoidListener>,
        parser: Processor<StdSyncHandler>,
        console: Console,
    }

    impl Pane {
        /// A pane of the size that has printed `line 1` to `line N` and then the lines of `then`, and shows a prompt.
        fn at_a_prompt(columns: usize, rows: usize, lines: u32, then: &[&str]) -> Pane {
            let term = Term::new(crate::osc::emulator(100, Osc52::OnlyCopy), &Cells { columns, rows }, VoidListener);
            let mut pane = Pane { term, parser: Processor::new(), console: Console { columns, rows, held: vec![String::new()] } };
            for number in 1..=lines {
                pane.line(&format!("line {number}"));
            }
            for text in then {
                pane.line(text);
            }
            pane.say("> ");
            pane
        }

        fn feed(&mut self, text: &str) {
            self.parser.advance(&mut self.term, text.as_bytes());
        }

        fn say(&mut self, text: &str) {
            self.feed(text);
            self.console.say(text);
        }

        fn line(&mut self, text: &str) {
            self.say(text);
            self.feed("\r\n");
            self.console.newline();
        }

        /// What the server does when it is told another size: the grid, then the console, which paints its screen again.
        fn resize(&mut self, columns: usize, rows: usize) {
            resize_grid(&mut self.term, columns, rows);
            self.console.resized(columns, rows);
            let picture = self.console.paint();
            self.feed(&picture);
            assert_eq!((self.term.columns(), self.term.screen_lines()), (columns, rows));
        }

        /// Every row, from the oldest line of the history to the last of the screen that has anything in it.
        fn rows(&self) -> Vec<String> {
            let grid = self.term.grid();
            let mut rows: Vec<String> = (grid.topmost_line().0..=grid.bottommost_line().0)
                .map(|line| (0..grid.columns()).map(|column| grid[Line(line)][Column(column)].c).collect::<String>().trim_end().to_string())
                .collect();
            while rows.last().is_some_and(String::is_empty) {
                rows.pop();
            }
            rows
        }
    }

    /// The rows of a pane that has printed `line 1` to `line N` and then `then`, and shows a prompt.
    fn rows_of(lines: u32, then: &[&str]) -> Vec<String> {
        (1..=lines).map(|number| format!("line {number}")).chain(then.iter().map(|row| row.to_string())).chain([">".to_string()]).collect()
    }

    #[test]
    fn a_grid_given_more_rows_and_painted_again_from_its_first_row_by_its_console_has_every_line_once_and_in_order() {
        for (columns, rows) in [(20, 9), (30, 9), (20, 40), (35, 20)] {
            let mut pane = Pane::at_a_prompt(20, 6, 20, &[]);
            assert_eq!(pane.rows(), rows_of(20, &[]), "before the resize");
            pane.resize(columns, rows);
            assert_eq!(pane.rows(), rows_of(20, &[]), "{columns}x{rows}: the lines that scrolled off");
        }
    }

    #[test]
    fn a_grid_given_more_rows_than_it_has_history_for_has_every_line_once_and_keeps_the_history_it_had() {
        for (lines, rows) in [(8, 12), (8, 40), (3, 12)] {
            let mut pane = Pane::at_a_prompt(20, 6, lines, &[]);
            let held = pane.term.history_size();
            pane.resize(20, rows);
            assert_eq!(pane.rows(), rows_of(lines, &[]), "{lines} lines, {rows} rows");
            assert_eq!(pane.term.history_size(), held, "{lines} lines, {rows} rows: the lines that scrolled off are still the history");
        }
    }

    #[test]
    fn a_grid_made_smaller_and_then_larger_again_has_every_line_once_and_in_order_after_each_painting() {
        let mut pane = Pane::at_a_prompt(20, 9, 20, &[]);
        for (columns, rows) in [(20, 4), (20, 9), (24, 5), (24, 12), (20, 6), (20, 9)] {
            pane.resize(columns, rows);
            assert_eq!(pane.rows(), rows_of(20, &[]), "{columns}x{rows}");
        }
    }

    #[test]
    fn a_grid_made_wider_where_a_wrapped_line_is_joined_has_every_line_once_and_keeps_the_history_it_had() {
        let long = "x".repeat(25);
        let mut pane = Pane::at_a_prompt(10, 6, 20, &[&long]);
        assert_eq!(pane.rows(), rows_of(20, &["xxxxxxxxxx", "xxxxxxxxxx", "xxxxx"]), "before the resize: three rows of a line of 25 letters");
        let held = pane.term.history_size();
        for (columns, rows) in [(30, 6), (30, 6), (40, 6)] {
            pane.resize(columns, rows);
            assert_eq!(pane.rows(), rows_of(20, &[&long]), "{columns}x{rows}: the line is one row, and the two lines that were pulled in by it are in the history");
            assert_eq!(pane.term.history_size(), held, "{columns}x{rows}: the lines that scrolled off are still the history");
        }
    }
}
