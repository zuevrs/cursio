//! What git said when the files of a turn could not be kept is its own words, with the folder of a person in them (a name in Russian, a flag,
//! a family of emoji): the line that is shown of it is cut where a whole cluster ends.

use super::*;
use crate::testkit::hostile;

#[test]
fn what_git_said_is_cut_between_whole_clusters() {
    hostile::each_cluster_at_the_cut(160, "tail", |what, line, kept| {
        let quiet = undo_state(&checkpoint::Error::Git(line.to_string()));
        assert_eq!(quiet.details, format!("git said: {kept}"), "{what} at the cut");
    });
}
