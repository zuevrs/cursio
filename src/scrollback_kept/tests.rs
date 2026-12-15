//! What a program's bytes do to how far back a pane is scrolled, on a screen with no window: the library takes it past the history, and the window puts it
//! back (`keep`, which `osc::advance` does after what it was given).

use super::*;
use crate::osc::{self, Taps};
use crate::testkit::term::Size;
use alacritty_terminal::event::Event as PtyEvent;
use alacritty_terminal::term::Osc52;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

/// The emulator's replies are of no interest here.
#[derive(Clone)]
struct Quiet;

impl EventListener for Quiet {
    fn send_event(&self, _: PtyEvent) {}
}

/// A pane that a program prints to.
struct Pane {
    term: Term<Quiet>,
    parser: Processor<StdSyncHandler>,
    taps: Taps,
}

impl Pane {
    fn new(columns: usize, lines: usize) -> Pane {
        let term = Term::new(osc::emulator(1_000, Osc52::Disabled), &Size(columns, lines), Quiet);
        Pane { term, parser: Processor::new(), taps: Taps::default() }
    }

    /// What the window does with what a program printed.
    fn print(&mut self, text: &str) {
        osc::advance(&mut self.parser, &mut self.term, &mut self.taps, None, text.as_bytes());
    }

    /// What the library does with it, with nothing done after.
    fn print_bare(&mut self, text: &str) {
        self.parser.advance(&mut self.term, text.as_bytes());
    }

    /// How far back the pane is, and how many rows of history there are.
    fn back_of(&self) -> (usize, usize) {
        (self.term.grid().display_offset(), self.term.grid().history_size())
    }

    /// What a frame reads of the pane: the cursor and each cell that is drawn.
    fn cells_read(&self) -> usize {
        let content = self.term.renderable_content();
        let _ = content.cursor;
        content.display_iter.count()
    }
}

/// A program that deletes the second row of the screen: the rows under it come up, and the pane that is scrolled back is taken one row further back with them.
const DELETES_A_ROW: &str = "\x1b[2;1H\x1b[M";

/// A pane of eight columns and six rows that has twenty-five rows of history, shown five rows back.
fn scrolled_back() -> Pane {
    let mut pane = Pane::new(8, 6);
    for number in 0..30 {
        pane.print(&format!("row {number}\r\n"));
    }
    pane.term.scroll_display(Scroll::Delta(5));
    assert_eq!(pane.back_of(), (5, 25));
    pane
}

#[test]
fn a_program_that_deletes_rows_of_the_screen_does_not_take_a_pane_further_back_than_its_history() {
    let mut pane = scrolled_back();
    for _ in 0..50 {
        pane.print(DELETES_A_ROW);
    }
    // Fifty rows went by under a pane that was five back: it is on the oldest row there is.
    assert_eq!(pane.back_of(), (25, 25));
    assert_eq!(pane.cells_read(), 8 * 6);
}

#[test]
fn the_library_takes_a_pane_further_back_than_its_history_when_nothing_puts_it_back() {
    // This is the fault that `keep` mends. When the library mends it, this test fails, and `keep` can go.
    let mut pane = scrolled_back();
    for _ in 0..50 {
        pane.print_bare(DELETES_A_ROW);
    }
    let (back, history) = pane.back_of();
    assert!(back > history, "{back} rows back of {history}");
}

#[test]
fn a_stream_that_leaves_the_pane_inside_its_history_does_not_move_it() {
    let (mut kept, mut bare) = (scrolled_back(), scrolled_back());
    kept.print("more\r\nrows\r\n");
    bare.print_bare("more\r\nrows\r\n");
    assert_eq!(kept.back_of(), bare.back_of());
    assert!(kept.back_of().0 > 5, "a pane that is scrolled back stays so, and is taken further by the rows that came: {:?}", kept.back_of());
}
