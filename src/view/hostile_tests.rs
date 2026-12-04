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
