//! The find bar over a line that never ends: one logical line of a million characters in the history of a terminal (what `cat` makes of a
//! minified bundle, a database dump or a base64 blob), looked through for a word, on the thread's CPU clock, so a busy machine does not
//! count against it. The find runs on the window's thread while it holds the lock on the terminal, so what it costs is what the window
//! does not do meanwhile and what the program that prints waits for. Measured on 2026-10-27 with the crate built at opt-level 0, which is the
//! slowest it is: 43 to 110 ms for each of the shapes below at 80, 200 and 1000 columns, so nothing is capped and these pin that it need not be.

use super::*;
use crate::lines::testing::Quiet;
use crate::testkit::mutate::thread_cpu_time;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::Column;
use alacritty_terminal::term::Config;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use std::time::Duration;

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

/// A terminal that has taken `line` in one piece, with no line feed in it: the grid breaks it at the right edge and marks the rows, and
/// the history is long enough to keep all of them.
fn terminal_with(columns: usize, line: &str) -> Term<Quiet> {
    let rows = 40;
    let held = line.chars().count() * 2 / columns + rows + 10;
    let mut term = Term::new(Config { scrolling_history: held, ..Config::default() }, &Size(columns, rows), Quiet);
    // The text goes in pieces, as a program writes it, and not as one slice of four megabytes.
    let mut parser = Processor::<StdSyncHandler>::new();
    for piece in line.as_bytes().chunks(1 << 16) {
        parser.advance(&mut term, piece);
    }
    term
}

/// How long `find_all` took on the thread's CPU, and what it found.
fn timed(term: &Term<Quiet>, query: &str) -> (Duration, Found) {
    let began = thread_cpu_time();
    let found = find_all(term, query, LIMIT);
    (thread_cpu_time().saturating_sub(began), found)
}

/// The shapes of a million characters that a find has to read: what is in them and what is asked for.
fn shapes() -> Vec<(&'static str, String, String)> {
    vec![
        ("prose that has the word often", "lorem ipsum dolor sit amet ".repeat(37_000), "dolor".to_string()),
        ("one letter, a word that is not there", "x".repeat(1_000_000), "needle".to_string()),
        ("one letter and a word that nearly fits at every place", "a".repeat(1_000_000), format!("{}b", "a".repeat(63))),
        ("accents and Cyrillic to be folded", "ÀÉÎÕÜ Привет МИР ".repeat(66_000), "привет мир".to_string()),
        ("wide characters", "漢字かな".repeat(250_000), "かな".to_string()),
        ("base64 with the word at the very end", format!("{}needle", "QUJDREVGR0hJSktMTU5PUFFSU1RVVldYWVo=".repeat(27_000)), "needle".to_string()),
    ]
}

#[test]
fn a_line_of_a_million_characters_is_looked_through_in_a_blink_at_any_width() {
    for columns in [80, 200, 1000] {
        for (what, line, query) in shapes() {
            let term = terminal_with(columns, &line);
            let (took, found) = timed(&term, &query);
            // Ten times what it took on the slowest build, so that a loaded machine and a slower one do not fail it, and a line that costs the
            // square of its length (a hundred times, here) or a pass for each match always does.
            assert!(took < Duration::from_secs(1), "{what} at {columns} columns took {took:?} of CPU time");
            let wanted = match what {
                "one letter, a word that is not there" | "one letter and a word that nearly fits at every place" => 0,
                "base64 with the word at the very end" => 1,
                _ => crate::search::LIMIT,
            };
            assert_eq!(found.matches.len(), wanted, "{what} at {columns} columns: the matches found");
        }
    }
}

#[test]
fn what_is_found_at_the_very_end_of_a_line_of_a_million_characters_is_where_it_is() {
    // The line ends 6 cells into a row at each of these widths, so that the word is the first 6 cells of the last row.
    let (_, line, query) = shapes().pop().expect("a shape");
    assert_eq!(line.chars().count() % 1000, 6);
    for columns in [80, 200, 1000] {
        let term = terminal_with(columns, &line);
        let found = find_all(&term, &query, LIMIT);
        let row = term.grid().cursor.point.line;
        assert_eq!(found.matches, vec![Match { start: Point::new(row, Column(0)), end: Point::new(row, Column(5)) }], "at {columns} columns");
        assert!(!found.truncated);
    }
}

#[test]
fn the_time_of_a_find_grows_with_the_length_of_the_line_and_not_faster() {
    // Ten times the line is about ten times the time: a find that cost the square of the length would cost a hundred times. The least of
    // four passes is taken, the first of which warms what the others find ready.
    let (_, whole, query) = shapes().remove(0);
    let tenth: String = whole.chars().take(100_000).collect();
    let (small, big) = (terminal_with(200, &tenth), terminal_with(200, &whole));
    let least = |term: &Term<Quiet>| (0..4).map(|_| timed(term, &query).0).min().expect("a time");
    let (small_took, big_took) = (least(&small).max(Duration::from_millis(1)), least(&big));
    assert!(big_took < small_took * 40, "100,000 characters took {small_took:?} and 1,000,000 took {big_took:?}");
}
