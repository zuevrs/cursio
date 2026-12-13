//! Text that is not ASCII, put through what shows a line of a paste to be confirmed (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between clusters.

use super::*;
use crate::testkit::hostile;

#[test]
fn a_line_of_a_paste_in_the_confirmation_is_cut_between_clusters_to_seventy_two() {
    hostile::each_cut(0, |text, _| {
        for line in [text.to_string(), hostile::long_of(text, 72)] {
            let out = preview_line(&line);
            if line.chars().count() <= 72 {
                assert_eq!(out, line);
                continue;
            }
            let kept = out.strip_suffix('\u{2026}').unwrap_or_else(|| panic!("{out:?} does not say that it was cut"));
            hostile::assert_cut_whole(&line, 72, kept);
        }
    });
}

#[test]
fn a_paste_of_any_text_is_counted_by_its_line_breaks_and_its_card_shows_four_lines_at_most() {
    hostile::each_cut(0, |text, _| {
        for body in [text.to_string(), format!("{text}\n{text}\r\n{text}\r{text}\n"), format!("\n\n{text}")] {
            let lines = paste_lines(&body);
            assert!(lines.iter().all(|line| !line.contains(['\n', '\r'])), "{body:?}: a line holds a break");
            assert_eq!(needs_paste_confirm(&body, false, true), (lines.len() >= 2).then_some(lines.len()), "{body:?}");
            assert_eq!(needs_paste_confirm(&body, true, true), None, "{body:?}: a program that asked for brackets is not asked about");
            assert_eq!(needs_paste_confirm(&body, false, false), None, "{body:?}: nor is a person who turned the question off");
            let card = paste_card_words(&body, lines.len());
            assert!(card.matches('\n').count() <= 4, "{body:?}: more than four lines on the card: {card:?}");
        }
    });
}

#[test]
fn a_paste_of_a_hundred_thousand_lines_is_counted_whole_and_its_card_is_four_lines_and_a_dots() {
    let text = "line of words\n".repeat(100_000);
    assert_eq!(paste_lines(&text).len(), 100_000);
    assert_eq!(needs_paste_confirm(&text, false, true), Some(100_000));
    assert_eq!(paste_card_words(&text, 100_000).to_string(), "line of words\nline of words\nline of words\nline of words\n\u{2026}");
}
