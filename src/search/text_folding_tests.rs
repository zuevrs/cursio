//! What the find of a terminal does with the words of other alphabets. It reads the cells of the screen and the history, one character
//! for each cell, folds each character by itself (`fold`, which is `fold::letter`: `İ` is `i`, and a capital sigma, `σ` and the `ς` that ends a word
//! are one letter, b2728) and compares them with the query folded the same way. A cell holds ONE character that takes room and, behind it, the
//! characters that take none (an accent apart from its letter, a joiner, a variation selector): the find reads the first and not the
//! rest, so a query that has one of those in it is never found, and a letter that has an accent apart from it is found by the letter alone.
//!
//! The marks are the cells of the match, and are held against the TEXT of the row as the cells keep it (what the program printed, less what
//! the terminal does not keep): the first cell of a match is where a character begins, the last is where one ends (the second of a wide
//! character), and the characters between are the letters that were typed.
use super::*;
use crate::lines::testing::{Quiet, feed, terminal};
use crate::testkit::text_folding_pairs::{self as pairs, Outcome, Pair};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::Column;
use alacritty_terminal::term::Config;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

/// The text that the cells of the first row keep, and for each column the byte where the character that covers it begins and ends.
fn first_row(term: &Term<Quiet>) -> (String, Vec<(usize, usize)>) {
    let grid = term.grid();
    let row = &grid[Line(0)];
    let mut text = String::new();
    let mut at: Vec<(usize, usize)> = Vec::new();
    for column in 0..grid.columns() {
        let cell = &row[Column(column)];
        if cell.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
            let last = at.last().copied().unwrap_or((0, 0));
            at.push(last);
            continue;
        }
        let from = text.len();
        text.push(cell.c);
        for mark in cell.zerowidth().into_iter().flatten() {
            text.push(*mark);
        }
        at.push((from, text.len()));
    }
    (text, at)
}

/// The terminal that has taken `text` and a line feed, and what it found for `query`.
fn on_screen(pair: &Pair) -> (Outcome, String) {
    let mut term = terminal(80, 5);
    feed(&mut term, &format!("{}\r\n", pair.text));
    let (shown, cells) = first_row(&term);
    let found = find_all(&term, pair.query, LIMIT);
    let ranges: Vec<std::ops::Range<usize>> = found
        .matches
        .iter()
        .filter(|one| one.start.line == Line(0) && one.end.line == Line(0))
        .map(|one| cells[one.start.column.0].0..cells[one.end.column.0].1)
        .collect();
    let kept = shown.trim_end().to_string();
    let outcome = if found.matches.is_empty() { Outcome::not_found() } else { Outcome::found_in(shown, ranges) };
    (outcome, kept)
}

#[test]
fn the_find_of_a_terminal_reads_one_character_for_each_cell_and_marks_whole_cells() {
    let golden = "YYY--Y--YYYYY--YYY--Y-YYYYYYY--Y--Y---YY-Y-YY--YYY-YYYYYY--";
    let deviations = [
        "ru_short_i_two_in_text",
        "ru_short_i_two_in_query",
        "vi_stacked_apart_in_text",
        "vi_stacked_apart_in_query",
        "ko_jamo_query_for_syllables",
        "ko_syllable_query_for_jamo",
        "family_whole",
        "flag_across_two_flags",
        "keycap_whole",
        "no_break_space_typed_as_space",
    ];
    let mut changed: Vec<&str> = Vec::new();
    let outcomes = pairs::run("terminal find", golden, &deviations, |pair| {
        let (outcome, kept) = on_screen(pair);
        if kept != pair.text {
            println!("FOLDING terminal find | the cells keep | {} | {kept:?}", pair.name);
            changed.push(pair.name);
        }
        outcome
    });
    println!("FOLDING terminal find | the cells keep | {changed:?}");
    for (pair, outcome) in pairs::PAIRS.iter().zip(&outcomes) {
        for range in &outcome.marked {
            let shown = outcome.shown.as_deref().unwrap_or(pair.text);
            let base: String = shown[range.clone()].chars().filter(|ch| unicode_width::UnicodeWidthChar::width(*ch) != Some(0)).map(fold).collect();
            let typed: String = pair.query.chars().map(fold).collect();
            assert_eq!(base, typed, "{}: the marked cells are not what was typed", pair.name);
        }
    }
    assert_eq!(changed, ["bidi_override_before_text", "byte_order_mark_before_text"], "the pairs whose text the cells do not keep as it was printed");
}

/// b2728: a sigma that ends a word is the sigma that stands in the middle of one, in the text and in the query, and the dotted capital of Turkish is the `i`.
#[test]
fn the_find_of_a_terminal_reads_a_final_sigma_as_a_sigma_and_the_dotted_capital_as_an_i() {
    let wanted = ["tr_dotted_capital_for_i", "tr_i_for_dotted_capital", "el_final_sigma_for_capital", "el_capital_for_final_sigma", "el_medial_and_final_sigma"];
    let missed: Vec<&str> = wanted.into_iter().filter(|name| !on_screen(pairs::PAIRS.iter().find(|pair| pair.name == *name).expect("a pair of the table")).0.found).collect();
    assert!(missed.is_empty(), "not found on the screen: {missed:?}");
}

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

#[test]
fn ten_thousand_lines_are_looked_through_in_a_bounded_time() {
    let mut term = Term::new(Config { scrolling_history: 10_000, ..Config::default() }, &Size(80, 24), Quiet);
    let mut parser = Processor::<StdSyncHandler>::new();
    for text in pairs::entries(10_000) {
        parser.advance(&mut term, format!("{text}\r\n").as_bytes());
    }
    pairs::within("terminal find", 8, || {
        for query in pairs::QUERIES {
            let found = find_all(&term, query, LIMIT);
            assert!(found.matches.windows(2).all(|two| (two[0].start.line, two[0].start.column) <= (two[1].start.line, two[1].start.column)), "{query:?}: oldest first");
        }
    });
}
