//! Lines that `gitops` shows a person and cuts to a length: what git said, a path or a branch name that was refused. The cut is where a whole cluster
//! ends (a flag, a family of emoji, a letter with its accent, a key cap), never inside one: a family is not left as the one emoji that began it.

use super::*;
use crate::testkit::hostile;

/// How many letters of what git said, and of a name or a path that was refused, are shown.
const MOST: usize = 200;

#[test]
fn the_line_of_what_git_said_is_cut_where_a_whole_cluster_ends() {
    hostile::each_cluster_at_the_cut(MOST, " and then it said more", |what, line, kept| {
        for output in [format!("fatal: {line}\n"), format!("hint: nothing to see\nerror: {line}"), format!("\n  {line}  \n")] {
            assert_eq!(gist(&output), kept, "{what}: {output:?}");
        }
    });
}

#[test]
fn a_path_that_is_refused_is_named_up_to_where_a_whole_cluster_ends() {
    // A NUL is no part of a path, so each of these is refused, and what is said of it is the start of it that a person can read.
    hostile::each_cluster_at_the_cut(MOST, "\0tail", |what, line, kept| {
        assert_eq!(clean(line), Err(Error::BadPath { path: kept.to_string() }), "{what}");
    });
}

#[test]
fn a_branch_name_that_is_refused_is_named_up_to_where_a_whole_cluster_ends() {
    let root = Path::new("/no/such/folder");
    // A blank is no part of a branch name, so each of these is refused before git is asked anything.
    hostile::each_cluster_at_the_cut(MOST, " tail", |what, line, kept| {
        for result in [switch(root, line), create_branch(root, line)] {
            assert_eq!(result, Err(Error::BadName { name: kept.to_string() }), "{what}");
        }
    });
}
