//! A person types the label of a forward in any script: it is cut where a whole cluster ends, so a flag or a family at the end of it is
//! kept whole or left out, and nothing typed is no label.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_label_of_a_forward_is_cut_between_whole_clusters() {
    hostile::each_cluster_at_the_cut(60, "tail", |what, line, kept| {
        assert_eq!(forward_label(line).as_deref(), Some(kept), "{what} at the cut");
    });
    assert_eq!(forward_label(""), None, "nothing typed is no label");
    assert_eq!(forward_label("staging").as_deref(), Some("staging"));
}
