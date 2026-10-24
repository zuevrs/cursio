//! A line of a listing that is cut to its width is cut between whole clusters (b132: `clip` took `chars().take(n)`).

use super::*;
use crate::testkit::hostile;

#[test]
fn a_line_cut_to_its_width_keeps_whole_clusters() {
    for width in [12, 24, 40] {
        hostile::each_cluster_at_the_cut(width - 1, "tail", |what, line, kept| {
            assert_eq!(clip(line, width), format!("{kept}\u{2026}"), "{what} at the cut of {width}");
        });
    }
    // A line that fits is only made one line, and an ordinary one is cut as it was.
    assert_eq!(clip("two   words", 20), "two words");
    assert_eq!(clip(&"x".repeat(30), 10), format!("{}\u{2026}", "x".repeat(9)));
}
