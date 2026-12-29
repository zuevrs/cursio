//! Text that is not ASCII, put through what clips the reply of a tool (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between whole clusters (never inside a family, a flag or a letter with its accent) and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_reply_of_a_tool_is_clipped_between_clusters_and_says_how_many_are_left() {
    hostile::each_cut(12, |text, most| {
        let out = clip_to(text, most);
        let letters = text.chars().count();
        if letters <= most {
            assert_eq!(out, text);
        } else {
            let kept = crate::graphemes::head(text, most);
            let left = letters - kept.chars().count();
            assert_eq!(out, format!("{kept}\n... ({left} more characters; ask for less)"));
        }
    });
}

/// What a person reads in the reply of a tool is not torn where the count ends: a cut by letters leaves half a family of emoji, one letter of a flag, or an `e` that lost its accent.
#[test]
fn a_reply_is_not_clipped_inside_a_family_a_flag_a_key_cap_or_a_letter_with_its_accent() {
    hostile::each_cluster_at_the_cut(20, " and the rest of the reply", |what, line, kept| {
        let out = clip_to(line, 20);
        let left = line.chars().count() - kept.chars().count();
        assert_eq!(out, format!("{kept}\n... ({left} more characters; ask for less)"), "cut at {what}");
    });
}
