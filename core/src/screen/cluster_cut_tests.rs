//! The app and the title of a window in the listing of `cursio screen windows` are cut between whole clusters (b132: `one_line` took `chars().take(n)`).

use super::*;
use crate::testkit::hostile;

#[test]
fn a_title_cut_to_its_column_keeps_whole_clusters() {
    for most in [18, 34] {
        hostile::each_cluster_at_the_cut(most - 1, "tail", |what, line, kept| {
            assert_eq!(one_line(line, most), format!("{kept}\u{2026}"), "{what} at the cut of {most}");
        });
    }
    // A text that fits is only made one line, and an ordinary one is cut as it was.
    assert_eq!(one_line("a   b", 9), "a b");
    assert_eq!(one_line(&"x".repeat(30), 10), format!("{}\u{2026}", "x".repeat(9)));
}
