//! Text that is not ASCII, put through what cuts the lines of a diff (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn a_line_of_a_diff_that_is_long_is_cut_between_letters_and_says_so() {
    hostile::each_cut(0, |text, _| {
        if text.is_empty() {
            return;
        }
        let long = text.repeat(MOST_SHOWN_LINE / text.chars().count() + 2);
        let out = cut_line(&long);
        assert!(out.ends_with(LINE_CUT) && out.chars().count() == MOST_SHOWN_LINE + LINE_CUT.chars().count(), "{} letters", out.chars().count());
        let body = format!("{long}\n{text}\n{long}");
        assert_eq!(cut_lines(body.clone()).lines().count(), body.lines().count());
        assert_eq!(cut_line(text), text);
    });
}

#[test]
fn a_hunk_that_starts_at_the_largest_number_does_not_begin_again_from_nothing() {
    let max = usize::MAX;
    let diff = parse(&format!("@@ -{max} +{max} @@\n context\n-gone\n+new\n context\n"));
    let lines = &diff.hunks[0].lines;
    assert_eq!(lines.len(), 4);
    for line in lines {
        for number in [line.old, line.new].into_iter().flatten() {
            assert_eq!(number, max, "{line:?}");
        }
    }
}
