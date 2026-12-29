//! The words that the window says of what the agent did to a page (the name of what it clicked, an address, the title of a tab, a message of
//! the console) are cut between whole clusters (b133: `cut` took `chars().take(n)`).

use super::*;
use crate::testkit::hostile;

#[test]
fn what_the_window_says_of_the_agents_acts_is_cut_between_whole_clusters() {
    for most in [12, 40, 48, 80, 120] {
        hostile::each_cluster_at_the_cut(most - 1, "tail", |what, line, kept| {
            assert_eq!(cut(line, most), format!("{kept}\u{2026}"), "{what} at the cut of {most}");
        });
    }
    // A text that fits is only made one line, and an ordinary one is cut as it was.
    assert_eq!(cut("two   words", 20), "two words");
    assert_eq!(cut(&"x".repeat(30), 10), format!("{}\u{2026}", "x".repeat(9)));
}
