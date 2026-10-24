//! The base branch that the probe of a merge is refused for, named to a person up to where a whole cluster ends and never inside a flag, a family of
//! emoji or a letter with its accent.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_base_that_the_probe_refuses_is_named_up_to_where_a_whole_cluster_ends() {
    // A blank is no part of a branch name, so it is refused before any git is run.
    hostile::each_cluster_at_the_cut(200, " tail", |what, line, kept| {
        let refused = probe_with(Path::new("git"), Path::new("/no/such/folder"), line, Duration::from_secs(1)).err();
        assert_eq!(refused, Some(Error::BadName { name: kept.to_string() }), "{what}");
    });
}
