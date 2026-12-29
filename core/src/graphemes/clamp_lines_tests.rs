//! `clamp_lines`: the cut of a text by its LINES, which the kit's `line_clamp` does not make (it counts only the lines that a wrap makes, never the ones
//! that a `\n` ends: a prompt of forty short lines was forty lines in a card of four, b562). The cut is at a break, so no cluster is split by it, and
//! a text that has no more lines than are asked for is given back whole and is not called cut.

use super::*;
use crate::testkit::hostile;

const FAMILY: &str = "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}";

/// `count` short lines, each with its number, joined by `\n` and with no break at the end.
fn lines(count: usize) -> String {
    (1..=count).map(|at| format!("line {at}")).collect::<Vec<_>>().join("\n")
}

/// The same cut as a person makes it by hand: split at every `\n`, let the empty piece after a break at the very end go, keep the first `most`
/// pieces; the carriage return that belonged to the break that is dropped goes with it.
fn by_hand(text: &str, most: usize) -> (String, bool) {
    if text.is_empty() {
        return (String::new(), false);
    }
    let mut pieces: Vec<&str> = text.split('\n').collect();
    if text.ends_with('\n') {
        pieces.pop();
    }
    if pieces.len() <= most {
        return (text.to_string(), false);
    }
    let mut kept = pieces[..most].join("\n");
    if most > 0 && kept.ends_with('\r') {
        kept.pop();
    }
    (kept, true)
}

#[test]
fn a_text_with_no_more_lines_than_the_count_is_given_back_whole_and_not_called_cut() {
    for text in ["", "a", "a b c", "a\nb", "a\nb\nc\nd", "a\nb\nc\nd\n", "a\r\nb\r\nc\r\nd\r\n", "\n", "   ", "a\n   ", FAMILY] {
        assert_eq!(clamp_lines(text, 4), (text, false), "{text:?}");
        assert_eq!(clamp_lines(text, usize::MAX), (text, false), "{text:?}");
    }
}

#[test]
fn a_prompt_of_one_four_and_five_lines() {
    assert_eq!(clamp_lines("one line", 4), ("one line", false));
    let four = lines(4);
    assert_eq!(clamp_lines(&four, 4), (four.as_str(), false), "four lines are four");
    let five = lines(5);
    assert_eq!(clamp_lines(&five, 4), ("line 1\nline 2\nline 3\nline 4", true), "five lines are one too many, and the break before the fifth goes with it");
}

#[test]
fn forty_short_lines_are_cut_to_exactly_as_many_lines_as_are_asked_for() {
    let text = lines(40);
    for most in 0..=45 {
        let (kept, cut) = clamp_lines(&text, most);
        assert_eq!(cut, most < 40, "{most} of 40");
        let shown = if kept.is_empty() { 0 } else { kept.split('\n').count() };
        assert_eq!(shown, most.min(40), "{most} of 40: {kept:?}");
        assert!(text.starts_with(kept), "what stays is the start of the text");
    }
    assert_eq!(clamp_lines(&text, 4).0, "line 1\nline 2\nline 3\nline 4");
}

#[test]
fn a_break_of_two_bytes_is_one_and_the_cut_text_does_not_end_in_half_of_it() {
    let text = "a\r\nb\r\nc\r\nd\r\ne";
    assert_eq!(clamp_lines(text, 4), ("a\r\nb\r\nc\r\nd", true), "the carriage return of the dropped break goes with its line feed");
    assert_eq!(clamp_lines(text, 5), (text, false));
    assert_eq!(clamp_lines("a\r\nb\r\n", 2), ("a\r\nb\r\n", false), "a break at the end begins no line");
    assert_eq!(clamp_lines("a\rb\rc", 1), ("a\rb\rc", false), "a lone carriage return is no break: gpui lays it out in its line");
    assert_eq!(clamp_lines("a\u{2028}b\u{2029}c\u{85}d", 1), ("a\u{2028}b\u{2029}c\u{85}d", false), "and nor are the separators of Unicode");
    assert_eq!(clamp_lines("a\r\n\r\n\r\nb", 2), ("a\r\n", true), "a blank line with its carriage return is a line");
}

#[test]
fn a_blank_line_and_a_line_of_only_spaces_are_lines() {
    assert_eq!(clamp_lines("a\n   \n\t\n\nb", 4), ("a\n   \n\t\n", true), "the fourth line is the blank one: only `b` is cut");
    assert_eq!(clamp_lines("\n\n\n\n\n\n", 4), ("\n\n\n", true), "six blank lines are four and two more");
    assert_eq!(clamp_lines("   \n   \n   \n   \n   ", 4), ("   \n   \n   \n   ", true));
    assert_eq!(clamp_lines("\n", 1), ("\n", false), "one blank line is one line");
}

#[test]
fn a_break_at_the_end_of_the_text_begins_no_line_but_a_blank_line_after_it_does() {
    assert_eq!(clamp_lines("a\nb\nc\nd\n", 4), ("a\nb\nc\nd\n", false));
    assert_eq!(clamp_lines("a\nb\nc\nd\n\n", 4), ("a\nb\nc\nd", true));
    assert_eq!(clamp_lines("a\n", 1), ("a\n", false));
    assert_eq!(clamp_lines("a\nb\n", 1), ("a", true));
}

#[test]
fn no_lines_asked_for_keeps_nothing_of_a_text_and_does_not_cut_what_is_not_there() {
    assert_eq!(clamp_lines("a", 0), ("", true));
    assert_eq!(clamp_lines("\n", 0), ("", true));
    assert_eq!(clamp_lines("", 0), ("", false));
}

#[test]
fn a_family_of_emoji_on_each_line_is_whole_in_what_stays() {
    let text = (0..6).map(|at| format!("{FAMILY} {at} {FAMILY}")).collect::<Vec<_>>().join("\n");
    let (kept, cut) = clamp_lines(&text, 4);
    assert!(cut);
    assert_eq!(kept.split('\n').count(), 4);
    assert_eq!(kept.matches(FAMILY).count(), 8, "four lines of two families, none half");
    assert!(kept.ends_with(FAMILY), "the cut is at the break: the line is whole to its last emoji");
}

/// The whole table with a count from none to six, and the whole table at once (a line for each text, so that some hold a break of their own: the
/// `controls` one has a `\r\n` in it): what is kept is the start of the text, ends where a cluster does, has no more lines than asked, is as long as it can
/// be, and a text that was cut is given back whole by a second cut.
#[test]
fn every_hostile_text_is_cut_by_lines_as_a_person_cuts_it_by_hand() {
    let mut all: Vec<(String, String)> = hostile::texts().into_iter().map(|(name, text)| (name.to_string(), text)).collect();
    let together = all.iter().map(|(_, text)| text.as_str()).collect::<Vec<_>>().join("\n");
    all.push(("all of them, a line for each".to_string(), together));
    let broken = all.iter().map(|(_, text)| text.as_str()).collect::<Vec<_>>().join("\r\n");
    all.push(("all of them, with carriage returns".to_string(), broken));
    for (name, text) in &all {
        for most in (0..=6).chain([40, usize::MAX]) {
            let (kept, cut) = clamp_lines(text, most);
            let (by_hand_kept, by_hand_cut) = by_hand(text, most);
            assert_eq!((kept, cut), (by_hand_kept.as_str(), by_hand_cut), "`{name}` cut to {most} lines");
            assert!(text.starts_with(kept), "`{name}`");
            assert!(is_edge(text, kept.len()), "`{name}` cut to {most} lines is not cut at the end of a cluster");
            assert_eq!(clamp_lines(kept, most), (kept, false), "`{name}`: what stays is no more than {most} lines");
        }
    }
}

#[test]
fn a_text_of_twenty_megabytes_is_cut_by_reading_only_its_first_lines() {
    let text = "a line of forty letters, so as to be long\n".repeat(500_000);
    assert!(text.len() > 20_000_000);
    let (kept, cut) = clamp_lines(&text, 4);
    assert!(cut);
    assert_eq!(kept.split('\n').count(), 4);
    assert!(kept.len() < 200, "{}", kept.len());
    let one_line = "x".repeat(20_000_000);
    assert_eq!(clamp_lines(&one_line, 4), (one_line.as_str(), false), "one line of any length is one line");
}
