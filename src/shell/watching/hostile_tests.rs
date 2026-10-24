//! What a computer said when it could not be asked is ssh's own words, and they name the computer that a person typed: the line of it that
//! a card or a notice says is cut where a whole cluster ends.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_first_line_of_what_a_computer_said_is_cut_between_whole_clusters() {
    hostile::each_cluster_at_the_cut(140, "tail", |what, line, kept| {
        assert_eq!(first_line(line), kept, "{what} at the cut");
    });
}
