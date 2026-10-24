//! What was selected on a screen is whatever was printed there, in any script: a line of it that is more than an agent is handed in one
//! paste (`LIMIT`) is cut where a whole cluster ends, never in the middle of a flag, a family of emoji or a letter with its accent.

use super::*;
use crate::testkit::hostile;

#[test]
fn one_line_of_more_than_the_limit_is_cut_between_whole_clusters() {
    hostile::each_cluster_at_the_cut(LIMIT, "tail", |what, line, kept| {
        let mut lines = vec![line.to_string()];
        assert_eq!(cut(&mut lines), 0, "{what}: one line is cut where it is and no line is taken off");
        assert_eq!(lines[0], format!("{kept}\u{2026}"), "{what} at the cut");
    });
}

#[test]
fn a_selection_that_is_one_line_of_flags_keeps_whole_flags() {
    // An odd letter first: the count ends between the two letters of a flag.
    let said = for_agent(&format!("a{}", "\u{1F1F7}\u{1F1FA}".repeat(LIMIT))).expect("words");
    let body = said.strip_suffix('\u{2026}').expect("a cut ends with the mark");
    let letters = body.chars().filter(|ch| ('\u{1F1E6}'..='\u{1F1FF}').contains(ch)).count();
    assert_eq!(letters % 2, 0, "a flag is two letters and one of them is left alone");
    assert!(body.chars().count() <= LIMIT);
}
