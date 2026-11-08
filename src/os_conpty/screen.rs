//! A screen for the tests of what a console gives: the grid that `terminal.rs` and the server make of the bytes they read, built the same way
//! (`osc::emulator`, `osc::advance`, which hears the marks of the prompts on the way), so that what a test asserts on is what a pane would show.

use crate::osc::{self, Taps};
use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::Cell;
use alacritty_terminal::term::{Osc52, Term};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use std::sync::{Arc, Mutex};

/// Nobody listens but for what the emulator would write back to the program (its answers to what the program asks of its screen): a test reads the
/// grid, what `Taps` heard, and says whether anything was answered.
#[derive(Clone, Default)]
pub(crate) struct Quiet(Arc<Mutex<Vec<String>>>);

impl EventListener for Quiet {
    fn send_event(&self, event: Event) {
        if let Event::PtyWrite(text) = event {
            self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push(text);
        }
    }
}

pub(crate) struct Size(pub usize, pub usize);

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

/// An emulator, and what has been heard in the bytes it was given.
pub(crate) struct Screen {
    pub term: Term<Quiet>,
    pub taps: Taps,
    parser: Processor<StdSyncHandler>,
    listener: Quiet,
}

impl Screen {
    pub fn new(columns: usize, rows: usize, scrollback: usize) -> Screen {
        let listener = Quiet::default();
        let term = Term::new(osc::emulator(scrollback, Osc52::OnlyCopy), &Size(columns, rows), listener.clone());
        Screen { term, taps: Taps::default(), parser: Processor::new(), listener }
    }

    /// The grid is given another size the way the server (`server::resize`) and a window give it to theirs; the console is told after it.
    pub fn resize(&mut self, columns: usize, rows: usize) {
        crate::os_pty::resize_grid(&mut self.term, columns, rows);
    }

    /// What the emulator wrote back to the program of the bytes it was given, in order: what a pane writes into the console's input of its own accord.
    pub fn said(&self) -> Vec<String> {
        self.listener.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
    }

    /// Bytes as a pane reads them from the console.
    pub fn feed(&mut self, bytes: &[u8]) {
        osc::advance(&mut self.parser, &mut self.term, &mut self.taps, None, bytes);
    }

    /// The letters of a row (a negative row is in the history, which the screen has when lines scrolled off its top), without the blanks at its end.
    pub fn row(&self, line: i32) -> String {
        let grid = self.term.grid();
        (0..grid.columns()).map(|column| grid[Line(line)][Column(column)].c).collect::<String>().trim_end().to_string()
    }

    /// What is on the screen and in the history, a row to a line, with no empty rows at the end: what a failure of a test shows.
    pub fn text(&self) -> String {
        let grid = self.term.grid();
        let mut rows: Vec<String> = (grid.topmost_line().0..=grid.bottommost_line().0).map(|line| self.row(line)).collect();
        while rows.last().is_some_and(String::is_empty) {
            rows.pop();
        }
        rows.join("\n")
    }

    /// The cell at a row and a column.
    pub fn cell(&self, line: i32, column: usize) -> &Cell {
        &self.term.grid()[Line(line)][Column(column)]
    }

    /// Where a word is: the row and the column it begins at, in the first row, from the oldest in the history, that has it.
    pub fn find(&self, word: &str) -> Option<(i32, usize)> {
        let grid = self.term.grid();
        (grid.topmost_line().0..=grid.bottommost_line().0).find_map(|line| {
            let row: String = (0..grid.columns()).map(|column| grid[Line(line)][Column(column)].c).collect();
            row.find(word).map(|byte| (line, row[..byte].chars().count()))
        })
    }
}
