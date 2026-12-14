//! What the card that sticks to the top of the Thread says of his words (`user_box::pinned`): a rule of the words and the width, logic only, no window. Nothing here pins a size, a colour
//! or a gap of the look; the widths are the room of the prose in points, and a glyph is counted at the widest that the face has.

use super::*;

/// The card's rule as it is counted where nothing is laid out: at the widest glyph (`pinned_estimate`).
fn pinned(words: &str, width: f32, open: bool) -> Pinned {
    super::pinned(words, width, open, &pinned_estimate(width))
}

fn lines(count: usize) -> String {
    (1..=count).map(|n| format!("line {n}")).collect::<Vec<_>>().join("\n")
}

/// A card wide enough for sixty-odd characters to the line, as the Thread's own column is.
const WIDE: f32 = 600.0;
/// A card that holds sixteen characters to the line.
const NARROW: f32 = 150.0;

#[test]
fn a_message_of_one_or_two_lines_is_shown_whole_and_has_no_more() {
    assert_eq!(pinned("fix the build", WIDE, false), Pinned { shown: "fix the build".into(), more: false });
    assert_eq!(pinned("one\ntwo", WIDE, false), Pinned { shown: "one\ntwo".into(), more: false });
}

#[test]
fn a_message_of_more_lines_shows_its_first_two_and_has_more_and_opens_to_all_of_them() {
    let shut = pinned(&lines(12), WIDE, false);
    assert_eq!(shut, Pinned { shown: "line 1\nline 2".into(), more: true });
    let open = pinned(&lines(12), WIDE, true);
    assert_eq!(open, Pinned { shown: lines(12), more: true });
    assert!(!pinned(&lines(PINNED_LINES), WIDE, false).more, "the lines that the card shows are no more than it shows");
    assert!(pinned(&lines(PINNED_LINES + 1), WIDE, false).more, "one line past them is");
}

#[test]
fn a_line_that_wraps_counts_as_the_lines_it_takes_at_the_width_of_the_card() {
    let forty = "word ".repeat(8);
    let forty = forty.trim();
    assert!(pinned(forty, NARROW, false).more, "forty characters are three lines at sixteen to the line");
    assert!(!pinned(forty, WIDE, false).more, "and one line in a wide card");
    assert!(!pinned("short line", NARROW, false).more);
    // Two lines that he ended by hand, each one wrapped, are four.
    assert!(!pinned(&format!("{forty}\n{forty}"), WIDE, false).more);
    assert!(pinned(&format!("{forty}\n{forty}"), NARROW, false).more);
}

#[test]
fn more_is_the_same_shut_and_open_at_every_width() {
    let texts = [String::new(), "one".to_string(), lines(2), lines(3), lines(40), "word ".repeat(300), format!("{}\n\n{}", "a".repeat(80), "b".repeat(80)), "```\ncode\n```".to_string()];
    for text in &texts {
        for width in [0.0, 1.0, NARROW, 300.0, WIDE, 2000.0, f32::NAN, f32::INFINITY] {
            assert_eq!(pinned(text, width, false).more, pinned(text, width, true).more, "{text:?} at {width}");
        }
    }
}

#[test]
fn a_line_that_only_fences_code_is_no_line_of_the_card() {
    let said = pinned("```rust\nlet x = 1;\n```\nthen make it work", WIDE, false);
    assert_eq!(said, Pinned { shown: "let x = 1;\nthen make it work".into(), more: false });
    // A block that is written on one line is words.
    assert_eq!(pinned("```a = 1```", WIDE, false).shown, "```a = 1```");
}

#[test]
fn air_between_paragraphs_costs_no_line_while_the_card_is_shut_and_stays_when_it_is_open() {
    assert_eq!(pinned("a\n\n\nb", WIDE, false), Pinned { shown: "a\nb".into(), more: false });
    assert_eq!(pinned("a\n\n\nb", WIDE, true).shown, "a\n\n\nb");
    assert_eq!(pinned("a\n   \nb\nc", WIDE, false), Pinned { shown: "a\nb".into(), more: true });
}

#[test]
fn a_message_of_one_very_long_word_is_cut_where_the_card_is_full_and_has_more() {
    let word = "x".repeat(200_000);
    let shut = pinned(&word, WIDE, false);
    assert!(shut.more);
    assert!(shut.shown.chars().count() <= pinned_reach(WIDE), "the card lays out what it can show and no more: {}", shut.shown.chars().count());
    assert_eq!(pinned(&word, WIDE, true).shown, shut.shown, "one line of it, shut or open");
}

#[test]
fn a_card_with_no_width_still_counts_every_line_and_never_divides_by_nothing() {
    for width in [0.0, -5.0, f32::NAN, f32::INFINITY] {
        let said = pinned("some words", width, false);
        assert!(said.more, "at {width} the words wrap to more than the card holds");
        assert!(!said.shown.is_empty());
    }
}

#[test]
fn a_message_that_is_only_fences_is_not_an_empty_card() {
    assert!(!pinned("```\n```", WIDE, false).shown.is_empty());
}

#[test]
fn a_message_of_twenty_megabytes_costs_what_its_first_lines_cost() {
    let big = "line of words in a very long message\n".repeat(600_000);
    let (shut, open) = (pinned(&big, WIDE, false), pinned(&big, WIDE, true));
    assert!(shut.more && open.more);
    assert_eq!(shut.shown.lines().count(), PINNED_LINES);
    assert!(open.shown.lines().count() <= 200, "an open card lays out at most the lines it has room for: {}", open.shown.lines().count());
}

#[test]
fn a_glyph_that_is_two_cells_wide_counts_as_two() {
    // Sixty-six cells to the line at this width: seventy narrow letters are a second line, and so are forty wide ones, which are eighty cells.
    let narrow = "a".repeat(66 * PINNED_LINES);
    let wide = "\u{4e2d}".repeat(33 * PINNED_LINES);
    assert!(!pinned(&narrow, WIDE, false).more, "two full lines are two");
    assert!(!pinned(&wide, WIDE, false).more, "and so are two lines of wide glyphs");
    assert!(pinned(&format!("{narrow}a"), WIDE, false).more);
    assert!(pinned(&format!("{wide}\u{4e2d}"), WIDE, false).more, "a wide glyph past the second line is a third");
}

#[test]
fn more_is_where_the_lines_that_the_window_laid_out_are_more_than_the_card_shows() {
    // The count is the window's own: a line that it sets over three lines is a card with `more`, and one that it sets on one line is not, whatever the estimate says of its length.
    let long = "word ".repeat(100);
    assert!(super::pinned(&long, WIDE, false, &|_| 3).more);
    assert!(!super::pinned(&long, WIDE, false, &|_| 1).more, "a line that the window sets on one line has no rest, long as it is");
    assert!(!super::pinned(&long, WIDE, false, &|_| 2).more);
    assert!(super::pinned("a\nb", WIDE, false, &|_| 2).more, "two lines that each take two are four");
    // The same shut and open, and a count of nothing is a line.
    assert_eq!(super::pinned(&long, WIDE, false, &|_| 3).more, super::pinned(&long, WIDE, true, &|_| 3).more);
    assert!(!super::pinned("one", WIDE, false, &|_| 0).more);
}

#[test]
fn the_window_is_asked_about_the_lines_that_matter_and_no_more() {
    let asked = std::cell::Cell::new(0usize);
    let said = super::pinned(&"line of words in a very long message\n".repeat(600_000), WIDE, false, &|_| {
        asked.set(asked.get() + 1);
        1
    });
    assert!(said.more);
    assert!(asked.get() <= PINNED_LINES + 2, "a message of twenty megabytes is read as far as the card shows and one line more: {}", asked.get());
}
