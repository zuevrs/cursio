//! The box of Gemini CLI 0.68.0 in a pane that has `COLORTERM=truecolor`, which Cursio gives every pane (`pty.rs`). The captures of the table (`real_screens_tests`) were taken with no such variable, and
//! show blank rows round the box; with it the agent draws a band of half blocks over the box and one under it, where the reader wanted ONE blank row between the box and the foot and found no box at all:
//! `cursio agent explain` had no prompt to show and the window's carry (`read_at`) lost the words typed on the agent's own screen when the pane was switched to its Thread. The three screens here are what a REAL
//! run of 2026-12-05 drew in that environment, 110 columns wide (`real_screens_tests::KEPT_FOR_A_TEST`). No agent runs.

use super::draft_frame::{Cursor, Held, look, prompt_row, read, read_at};
use super::gemini::DRAFT_FRAME;
use super::real_screens_tests::screens_of;

const COLUMNS: usize = 110;
const EMPTY: &str = include_str!("real_screens/gemini-0.68.0_110x24_truecolor_empty.txt");
const TYPED: &str = include_str!("real_screens/gemini-0.68.0_110x24_truecolor_typed.txt");
const WRAPPED: &str = include_str!("real_screens/gemini-0.68.0_110x24_truecolor_wrapped.txt");
/// What was typed in the box of `TYPED`, and in `WRAPPED` with `w01` to `w40` after it.
const SHORT: &str = "draft check 4821";

fn forty() -> String {
    format!("{SHORT} {}", (1..=40).map(|number| format!("w{number:02}")).collect::<Vec<_>>().join(" "))
}

fn rows_of(screen: &str) -> Vec<String> {
    screen.lines().map(str::to_string).collect()
}

fn text_of(rows: &[String]) -> String {
    let mut text = rows.join("\n");
    text.push('\n');
    text
}

/// The rows of the upper band and of the lower band of a screen.
fn bands(screen: &str) -> (usize, usize) {
    let rows = rows_of(screen);
    let upper = rows.iter().position(|row| row.starts_with('\u{2584}')).expect("the upper band");
    let lower = rows.iter().position(|row| row.starts_with('\u{2580}')).expect("the lower band");
    (upper, lower)
}

/// `screen` with its row `at` written as `row`.
fn with_row(screen: &str, at: usize, row: &str) -> String {
    let mut rows = rows_of(screen);
    rows[at] = row.to_string();
    text_of(&rows)
}

/// Where the cursor stands when the words end: after the last character of the row that has `last`.
fn cursor_after(screen: &str, last: &str) -> Cursor {
    let (row, line) = screen.lines().enumerate().find(|(_, line)| line.starts_with(' ') && line.contains(last)).expect("the row of the last word");
    Cursor { column: line.chars().count(), row }
}

#[test]
fn the_three_screens_are_what_they_say_a_band_over_the_box_and_a_band_under_it_and_the_foot_of_two_rows_under_that() {
    for (screen, words) in [(EMPTY, "Type your message or @path/to/file"), (TYPED, SHORT), (WRAPPED, "w40")] {
        let (upper, lower) = bands(screen);
        let rows = rows_of(screen);
        assert!(rows[upper + 1].starts_with(" > "), "the mark stands right under the upper band: {:?}", rows[upper + 1]);
        assert!(rows[lower - 1].contains(words), "the words end right over the lower band: {:?}", rows[lower - 1]);
        assert!(rows[lower + 1].contains("workspace (/directory)"), "the names of the foot stand right under the lower band");
        assert_eq!(rows.len(), lower + 3, "the values of the foot are the last row");
        assert!(!rows[upper..=lower + 1].iter().any(String::is_empty), "no blank row is drawn between the bands and the foot");
    }
}

#[test]
fn an_empty_box_reads_as_nothing_a_short_text_as_its_words_and_forty_words_as_one_text_whole() {
    assert_eq!(look(&DRAFT_FRAME, EMPTY, COLUMNS), Held::Nothing, "the placeholder is not words");
    assert_eq!(read(&DRAFT_FRAME, TYPED, COLUMNS).as_deref(), Some(SHORT));
    // The agent wrapped the line over two rows: the reader gives the one line the person typed, not its first row.
    assert_eq!(read(&DRAFT_FRAME, WRAPPED, COLUMNS), Some(forty()));
}

#[test]
fn the_window_reads_the_same_with_the_cursor_where_the_words_end() {
    assert_eq!(read_at(&DRAFT_FRAME, TYPED, COLUMNS, Some(cursor_after(TYPED, SHORT))).as_deref(), Some(SHORT));
    assert_eq!(read_at(&DRAFT_FRAME, WRAPPED, COLUMNS, Some(cursor_after(WRAPPED, "w40"))), Some(forty()));
    assert_eq!(read_at(&DRAFT_FRAME, EMPTY, COLUMNS, None), None, "an empty box gives no words");
}

#[test]
fn explain_finds_the_first_row_of_the_box_and_the_carry_reads_the_whole() {
    let first = |screen| prompt_row(screen, COLUMNS).expect("a prompt on the screen");
    assert!(first(EMPTY).starts_with('>'), "an empty box has its prompt too: {:?}", first(EMPTY));
    assert_eq!(first(TYPED), format!("> {SHORT}"));
    // The first row of forty words is the row the agent filled, and no more of them.
    let row = first(WRAPPED);
    assert!(row.starts_with(&format!("> {SHORT} w01 w02")) && row.ends_with(" w20 w21"), "{row:?}");
    assert!(!row.contains("w22"), "the second row is not in it: {row:?}");
    assert_eq!(read_at(&DRAFT_FRAME, WRAPPED, COLUMNS, None), Some(forty()), "the whole is what the carry takes");
}

#[test]
fn a_band_is_the_edge_only_as_a_pair_that_stands_where_the_card_says() {
    for (screen, words) in [(TYPED, Some(SHORT.to_string())), (WRAPPED, Some(forty()))] {
        let (upper, lower) = bands(screen);
        let read_of = |text: &str| read(&DRAFT_FRAME, text, COLUMNS);
        // The old look, the one of the captures: blank rows where the bands are, is read as before.
        assert_eq!(read_of(&with_row(&with_row(screen, upper, ""), lower, "")), words);
        // A lower band with no upper band over the words is something else of the agent's.
        assert_eq!(read_of(&with_row(screen, upper, "")), None);
        assert_eq!(read_of(&with_row(screen, upper, "a reply of the agent")), None);
        // What is over the upper band is not looked at, and a blank row between the band and the mark is not the box of the card.
        assert_eq!(read_of(&with_row(screen, upper - 1, &"\u{2584}".repeat(COLUMNS))), words);
        let mut rows = rows_of(screen);
        rows.insert(upper + 1, String::new());
        assert_eq!(read_of(&text_of(&rows)), None);
        // A lower band that is short, that has another glyph in it, or that is the upper band.
        assert_eq!(read_of(&with_row(screen, lower, &"\u{2580}".repeat(7))), None);
        assert_eq!(read_of(&with_row(screen, lower, &format!("{}x", "\u{2580}".repeat(COLUMNS - 1)))), None);
        assert_eq!(read_of(&with_row(screen, lower, &"\u{2584}".repeat(COLUMNS))), None);
        // A lower band with no foot under it is a screen that is not at its box.
        let mut rows = rows_of(screen);
        rows.truncate(lower + 1);
        assert_eq!(read_of(&text_of(&rows)), None);
    }
}

#[test]
fn only_the_footed_look_takes_a_band_for_the_blank_row() {
    // Codex draws its box with a blank row before its own rows. A band of half blocks in that place, with another band over the box, is not what Codex draws, and its reader does not take it.
    let screen = screens_of("codex").find(|screen| screen.state == "typed" && screen.columns == 110).expect("a typed screen of Codex");
    let frame = screen.frame().expect("the card of Codex has a frame");
    assert_eq!(read(frame, screen.text, screen.columns).as_deref(), screen.words, "the capture reads as it did");
    let rows = rows_of(screen.text);
    let used = rows.iter().rposition(|row| !row.is_empty()).expect("a row that is not blank");
    let gap = rows[..used].iter().rposition(String::is_empty).expect("the blank row before the foot");
    let first = rows[..gap].iter().rposition(|row| row.starts_with('\u{bb}') || row.starts_with('\u{203a}')).expect("the first row of the box");
    assert_eq!(gap, first + 1, "the blank row stands right under the one row of the box");
    let mut banded = rows.clone();
    banded[gap] = "\u{2580}".repeat(screen.columns);
    banded[first.saturating_sub(1)] = "\u{2584}".repeat(screen.columns);
    assert_eq!(read(frame, &text_of(&banded), screen.columns), None, "the band is no blank row for a card that is not `Footed`");
}
