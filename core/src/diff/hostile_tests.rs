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
        // Mended to the new fact: the cut is between whole clusters, so what is kept is what `graphemes::head` keeps: the most letters only
        // where no cluster is at the cut, and nothing where the text is one endless cluster (a chain of emoji with joiners). It was always
        // exactly the most when the cut was by letters, and that tore a flag or a family in two.
        let kept = out.strip_suffix(LINE_CUT).expect("a line that is cut says so");
        assert_eq!(kept, crate::graphemes::head(&long, MOST_SHOWN_LINE), "{} letters", kept.chars().count());
        assert!(kept.chars().count() <= MOST_SHOWN_LINE, "{} letters", kept.chars().count());
        let body = format!("{long}\n{text}\n{long}");
        assert_eq!(cut_lines(body.clone()).lines().count(), body.lines().count());
        assert_eq!(cut_line(text), text);
    });
}

#[test]
fn a_flag_or_a_family_at_the_cut_of_a_line_of_a_diff_is_kept_whole_or_left_out() {
    hostile::each_cluster_at_the_cut(MOST_SHOWN_LINE, "tail", |what, line, kept| {
        assert_eq!(cut_line(line), format!("{kept}{LINE_CUT}"), "{what} at the cut");
        assert_eq!(cut_lines(format!("{line}\nshort")), format!("{kept}{LINE_CUT}\nshort"), "{what} at the cut, in a text");
    });
}

#[test]
fn a_flag_or_a_family_at_the_cut_of_a_name_that_is_handed_to_an_agent_is_kept_whole_or_left_out() {
    // `plain` keeps `most - 1` letters of a text that is longer than `most` and ends it with one mark (build110, t4: it cut by `char`s, and a family of
    // emoji at the cut was torn into a man and a joiner).
    hostile::each_cluster_at_the_cut(MOST_SENT_LINE - 1, ".txt", |what, name, kept| {
        assert_eq!(plain(name, MOST_SENT_LINE), format!("{kept}\u{2026}"), "{what} at the cut");
    });
    assert_eq!(plain("abcdef", 6), "abcdef", "a text of exactly the most is not cut");
    assert_eq!(plain("abcdefg", 6), "abcde\u{2026}");
    assert_eq!(plain("a\tb\u{7}c", 10), "a    b\u{fffd}c", "a tab is four spaces and a bell is a mark");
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
