//! Why a computer cannot be reached is ssh's own words, and they name the computer and the folder that a person typed: the line that the
//! rail says of it is cut where a whole cluster ends.

use super::*;
use crate::testkit::hostile;

#[test]
fn why_a_computer_could_not_be_asked_is_cut_between_whole_clusters() {
    hostile::each_cluster_at_the_cut(120, "tail", |what, line, kept| {
        let now = std::time::Instant::now();
        let mut watch = Watch::new("devbox", now);
        watch.answered(Err(line.to_string()), now);
        assert_eq!(watch.why.as_deref(), Some(kept), "{what} at the cut");
    });
}
