//! Where a written address ends when the text around it is not written in ASCII: the marks that end a sentence or a clause in Chinese, Japanese and
//! Arabic text, the ellipsis and the closing guillemet are no part of an address, as the full stop and the closing bracket are not. One test for each kind
//! of mark; the ASCII ones are in `links.rs`.

use super::*;
use crate::lines::testing::{feed, terminal};
use alacritty_terminal::index::{Column, Line};

fn addresses(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    find_addresses(&chars).into_iter().map(|range| chars[range].iter().collect()).collect()
}

fn at(line: i32, column: usize) -> Point {
    Point::new(Line(line), Column(column))
}

#[test]
fn an_address_ends_before_the_ideographic_full_stop_and_its_forms_in_full_and_half_width() {
    for stop in ['\u{3002}', '\u{ff0e}', '\u{ff61}'] {
        assert_eq!(addresses(&format!("详见 https://example.com/docs{stop}")), ["https://example.com/docs"], "{stop:?} at the end of the line");
        assert_eq!(addresses(&format!("https://example.com/docs{stop} 然后")), ["https://example.com/docs"], "{stop:?} before a blank");
        // Chinese and Japanese are written with no blank after the stop: the next sentence is right behind it.
        assert_eq!(addresses(&format!("https://example.com/docs{stop}更多信息")), ["https://example.com/docs"], "{stop:?} with the next sentence behind it");
        assert_eq!(addresses(&format!("https://example.com/docs{stop}{stop}{stop}")), ["https://example.com/docs"], "{stop:?} three times");
    }
}

#[test]
fn a_full_stop_that_an_input_method_typed_for_the_dot_of_a_name_stays_in_the_address() {
    // `。` is what a Chinese or a Japanese input method types for a dot, and a name written with it is the same name (the browser reads it as a dot).
    assert_eq!(addresses("https://example\u{3002}com/docs"), ["https://example\u{3002}com/docs"]);
    assert_eq!(addresses("https://www\u{ff0e}example\u{ff61}com/ end"), ["https://www\u{ff0e}example\u{ff61}com/"]);
    // Only between two letters or digits of the name: behind the name, or before a mark, it ends the sentence.
    assert_eq!(addresses("https://example.com/\u{3002}更多"), ["https://example.com/"]);
}

#[test]
fn an_address_ends_before_the_fullwidth_comma_and_the_marks_that_stand_for_the_clauses_of_cjk_text() {
    let marks = [
        ("fullwidth comma", '\u{ff0c}'),
        ("ideographic comma", '\u{3001}'),
        ("halfwidth ideographic comma", '\u{ff64}'),
        ("fullwidth semicolon", '\u{ff1b}'),
        ("fullwidth colon", '\u{ff1a}'),
        ("fullwidth exclamation mark", '\u{ff01}'),
        ("fullwidth question mark", '\u{ff1f}'),
    ];
    for (name, mark) in marks {
        for after in ["", " next", "然后", "abc"] {
            assert_eq!(addresses(&format!("see https://example.com/a?b=1{mark}{after}")), ["https://example.com/a?b=1"], "{name} then {after:?}");
        }
    }
}

#[test]
fn an_address_ends_before_the_ellipsis_character_after_it_and_keeps_one_that_is_inside_it() {
    assert_eq!(addresses("see https://example.com/docs\u{2026}"), ["https://example.com/docs"]);
    assert_eq!(addresses("see https://example.com/docs\u{2026} and more"), ["https://example.com/docs"]);
    assert_eq!(addresses("see https://example.com/docs\u{2026}\u{2026}"), ["https://example.com/docs"], "two of them");
    // Cut together with the marks that were cut before, whichever comes first.
    assert_eq!(addresses("https://example.com/docs.\u{2026}"), ["https://example.com/docs"]);
    assert_eq!(addresses("https://example.com/docs\u{2026}."), ["https://example.com/docs"]);
    assert_eq!(addresses("https://example.com/docs\u{2026}?!"), ["https://example.com/docs"]);
    // An address that was shortened to be shown has it inside: that is the address as it was written.
    assert_eq!(addresses("https://example.com/\u{2026}/docs ok"), ["https://example.com/\u{2026}/docs"]);
}

#[test]
fn an_address_ends_before_the_closing_guillemet_that_closes_what_was_opened_before_it() {
    assert_eq!(addresses("voir \u{ab}https://example.com/docs\u{bb}"), ["https://example.com/docs"]);
    assert_eq!(addresses("voir \u{ab}https://example.com/docs\u{bb}, puis"), ["https://example.com/docs"]);
    assert_eq!(addresses("\u{2039}https://example.com/docs\u{203a}."), ["https://example.com/docs"]);
    // Under a bracket, a guillemet and a mark of the sentence, whichever the order.
    assert_eq!(addresses("(see \u{ab}https://example.com/a\u{bb})"), ["https://example.com/a"]);
    assert_eq!(addresses("see \u{ab}https://example.com/a\u{bb}.\u{2026}"), ["https://example.com/a"]);
    // They are counted in the address as the round and the square brackets are: a pair inside it is a part of it, and one behind the pair is not.
    assert_eq!(addresses("https://example.com/\u{ab}a\u{bb} is"), ["https://example.com/\u{ab}a\u{bb}"]);
    assert_eq!(addresses("\u{ab}https://example.com/\u{ab}a\u{bb}\u{bb}"), ["https://example.com/\u{ab}a\u{bb}"]);
    // Each kind is counted apart from the others: a round bracket opened inside makes no room for a guillemet that closes.
    assert_eq!(addresses("(https://example.com/a(b)\u{bb}"), ["https://example.com/a(b)"]);
}

#[test]
fn an_address_ends_before_the_arabic_comma_semicolon_question_mark_and_full_stop() {
    for (name, mark) in [("comma", '\u{60c}'), ("semicolon", '\u{61b}'), ("question mark", '\u{61f}'), ("full stop", '\u{6d4}')] {
        assert_eq!(addresses(&format!("see https://example.com/docs{mark}")), ["https://example.com/docs"], "{name} at the end of the line");
        assert_eq!(addresses(&format!("https://example.com/docs{mark} next")), ["https://example.com/docs"], "{name} before a blank");
        assert_eq!(addresses(&format!("https://example.com/docs{mark}{mark}")), ["https://example.com/docs"], "{name} twice");
        assert_eq!(addresses(&format!("(https://example.com/docs{mark})")), ["https://example.com/docs"], "{name} inside a bracket");
    }
}

#[test]
fn the_mark_behind_an_address_is_not_a_cell_of_its_link_in_the_output() {
    let mut term = terminal(60, 3);
    // Two wide letters and a blank (five cells), then the address in cells 5 to 28, then the ideographic full stop, which is two cells wide.
    feed(&mut term, "详见 https://example.com/docs。更多\r\n");
    let link = link_at(&term, at(0, 20)).expect("the address");
    assert_eq!(link.uri, "https://example.com/docs");
    assert_eq!((link.span.start, link.span.end), (at(0, 5), at(0, 28)));
    assert!(link_at(&term, at(0, 28)).is_some(), "the last letter of the address");
    assert!(link_at(&term, at(0, 29)).is_none(), "the stop is no link");
    assert!(link_at(&term, at(0, 31)).is_none(), "nor is the text after it");
}
