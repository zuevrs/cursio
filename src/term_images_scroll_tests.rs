//! Where a picture is while the text scrolls. The store anchors a picture to the row the cursor was on and the length of the history then (`Placement::current_line`), and the window reads
//! the row from the length of the history that is there now. A history that is full drops its oldest row for each new one and keeps its length, and one that is cleared has none: so a
//! picture shown while the history is full never goes up with the text, and one that had scrolled into a history that was cleared comes back on the screen at the row it was shown on.

use crate::mcp::base64;
use crate::term_images::ImageStore;
use crate::testkit::term::Size;
use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions as _;
use alacritty_terminal::term::{Config, Term};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

struct Quiet;
impl EventListener for Quiet {}

/// A screen of 20 columns and 5 rows whose history keeps `history` rows.
fn terminal(history: usize) -> Term<Quiet> {
    Term::new(Config { scrolling_history: history, ..Config::default() }, &Size(20, 5), Quiet)
}

/// `rows` lines of text, each ended with a line feed, so that the screen scrolls by that many once it is full.
fn print(term: &mut Term<Quiet>, rows: usize) {
    let text: String = (0..rows).map(|n| format!("row {n}\r\n")).collect();
    Processor::<StdSyncHandler>::new().advance(term, text.as_bytes());
}

/// A picture of one pixel that a program shows (`a=T`) where the cursor of `term` is, as the pane's scanner puts it into the store.
fn show(store: &mut ImageStore, term: &Term<Quiet>) -> i32 {
    let line = term.grid().cursor.point.line.0;
    let pixel = base64(&[255, 0, 0, 255]);
    store.handle_kitty(format!("a=T,f=32,s=1,v=1,i=9;{pixel}").as_bytes(), line, 0, term.grid().history_size()).unwrap();
    line
}

#[test]
fn a_picture_shown_while_the_history_is_full_goes_up_with_the_text() {
    let mut term = terminal(100);
    print(&mut term, 300);
    assert_eq!(term.grid().history_size(), 100, "the history is full from here on");
    let mut store = ImageStore::new();
    let line = show(&mut store, &term);
    let picture = store.placements()[0].clone();
    assert_eq!(picture.current_line(term.grid().history_size()), line);
    // Three rows of text come, and the screen scrolls by three: the picture is three rows higher.
    print(&mut term, 3);
    assert_eq!(term.grid().history_size(), 100, "a full history keeps its length");
    assert_eq!(picture.current_line(term.grid().history_size()), line - 3, "the picture went up with the text");
}

#[test]
fn a_picture_that_scrolled_into_a_history_that_is_cleared_does_not_come_back_on_the_screen() {
    let mut term = terminal(100);
    print(&mut term, 30);
    let mut store = ImageStore::new();
    show(&mut store, &term);
    let picture = store.placements()[0].clone();
    print(&mut term, 20);
    assert!(picture.current_line(term.grid().history_size()) < 0, "the picture is in the history now");
    // What Clear Scrollback does: the rows of the history are gone, and the picture with them.
    term.grid_mut().clear_history();
    let row = picture.current_line(term.grid().history_size());
    assert!(row < 0 || row >= term.screen_lines() as i32, "the picture is at row {row} of a screen of {} rows", term.screen_lines());
}
