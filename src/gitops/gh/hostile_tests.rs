//! The base branch that a pull request is refused for, named to a person up to where a whole cluster ends and never inside a flag, a family of
//! emoji or a letter with its accent.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_base_that_a_pull_request_refuses_is_named_up_to_where_a_whole_cluster_ends() {
    // A title is there and the base has a blank in it, so it is refused before `gh` is run, and nothing is asked of a folder.
    hostile::each_cluster_at_the_cut(200, " tail", |what, line, kept| {
        let result = pr_create(Path::new("/no/such/folder"), "A title", "", Some(line), false);
        assert_eq!(result, Err(Error::BadName { name: kept.to_string() }), "{what}");
    });
}
