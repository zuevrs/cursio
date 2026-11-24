//! Resetting a terminal (`terminal/reset.rs`), tried on the emulator alone: no program runs, and the bytes are what a program would have printed.

use super::reset::reset_term;
use crate::session::GridSize;
use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::{Config, Term, TermMode};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

struct Quiet;
impl EventListener for Quiet {}

/// A screen of `cols` by `rows` that has been printed `bytes`.
fn screen(cols: usize, rows: usize, bytes: &str) -> Term<Quiet> {
    let mut term = Term::new(Config::default(), &GridSize { cols, rows }, Quiet);
    print(&mut term, bytes);
    term
}

fn print(term: &mut Term<Quiet>, bytes: &str) {
    Processor::<StdSyncHandler>::new().advance(term, bytes.as_bytes());
}

/// The letters of the first row of the screen, without the blanks at its end.
fn first_row(term: &Term<Quiet>) -> String {
    let row: String = (0..term.columns()).map(|column| term.grid()[Line(0)][Column(column)].c).collect();
    row.trim_end().to_string()
}

#[test]
fn a_reset_clears_the_screen_and_the_lines_above_it_and_puts_the_cursor_home() {
    let lines: String = (0..12).map(|n| format!("line {n}\r\n")).collect();
    let mut term = screen(20, 4, &lines);
    assert!(term.grid().history_size() > 0, "twelve lines on a screen of four have scrolled off");
    assert!(term.grid().cursor.point.line != Line(0), "the cursor is down the screen");
    reset_term(&mut term);
    assert_eq!(term.grid().history_size(), 0, "the lines above the screen are gone");
    assert_eq!(first_row(&term), "", "and the screen is blank");
    assert_eq!((term.grid().cursor.point.line, term.grid().cursor.point.column), (Line(0), Column(0)), "the cursor is at the top left");
}

#[test]
fn a_reset_turns_off_what_a_program_left_on() {
    // The mouse reported as letters, the alternate screen, bracketed paste and the application's cursor keys: what a program that was killed in its drawing leaves.
    let mut term = screen(20, 4, "\x1b[?1000h\x1b[?1006h\x1b[?2004h\x1b[?1h\x1b[?1049h");
    for mode in [TermMode::MOUSE_REPORT_CLICK, TermMode::SGR_MOUSE, TermMode::BRACKETED_PASTE, TermMode::APP_CURSOR, TermMode::ALT_SCREEN] {
        assert!(term.mode().contains(mode), "{mode:?} was turned on");
    }
    reset_term(&mut term);
    assert_eq!(*term.mode(), TermMode::default(), "every mode is what a new terminal has");
}

#[test]
fn text_after_a_reset_begins_at_the_top_of_a_blank_screen() {
    let mut term = screen(20, 4, "left over\r\nfrom before");
    reset_term(&mut term);
    print(&mut term, "$ ");
    assert_eq!(first_row(&term), "$", "the old words are not under the new ones");
}

#[test]
fn a_reset_keeps_the_size_and_asked_twice_is_the_same_as_once() {
    let mut term = screen(30, 5, "\x1b[2;4r\x1b[?1000hsome words");
    reset_term(&mut term);
    let once = (term.columns(), term.screen_lines(), *term.mode(), first_row(&term));
    reset_term(&mut term);
    assert_eq!((term.columns(), term.screen_lines(), *term.mode(), first_row(&term)), once, "a second reset changes nothing");
    assert_eq!((once.0, once.1), (30, 5), "the screen is the size it was");
    // A scrolling region of three rows does not survive: a line that is fed past the last row scrolls the whole screen.
    let mut term = screen(30, 5, "\x1b[2;4r");
    reset_term(&mut term);
    print(&mut term, "top\r\n\r\n\r\n\r\n\r\nbottom");
    assert!(term.grid().history_size() > 0, "the lines went into the history, which only a screen that scrolls as a whole does");
}
