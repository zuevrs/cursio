//! What a page, a person's typing or a browser that goes down can make the host and the command do or say without end: a page that goes on changing its address, a dialog
//! that is raised in a loop, an address of megabytes, a width of a million points, a command of megabytes, text that is cut inside a letter, a folder that the host keeps
//! for as long as it lives, and a host that ends before it answers. Each is bounded, or told in its own words.

use super::*;
use crate::testkit::hostile;

#[test]
fn what_an_agent_is_told_of_a_page_is_cut_between_whole_clusters() {
    for most in [12, 40, 160, 400] {
        hostile::each_cluster_at_the_cut(most - 1, "tail", |what, line, kept| {
            assert_eq!(shorten(line, most), format!("{kept}\u{2026}"), "{what} at the cut of {most}");
        });
    }
}
