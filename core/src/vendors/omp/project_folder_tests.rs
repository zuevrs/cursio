//! The name of the folder that omp and pi keep the sessions of a folder in (b4927). Their own code takes ONE slash (or backslash) off the front of the path (`replace(/^[/\\]/, "")`), and
//! `project_folder` took every slash off, so a path that begins with two (a place of the network, `//host/share`) had the name of another folder than the one the agent writes to.

use super::*;

#[test]
fn one_slash_or_backslash_at_the_front_goes_and_no_more_as_the_agents_own_code_has_it() {
    assert_eq!(project_folder(Path::new("/w/app")), "--w-app--");
    assert_eq!(project_folder(Path::new("//host/share/app")), "---host-share-app--", "the second slash is a dash, as the agent writes it");
    assert_eq!(project_folder(Path::new(r"\\server\share\app")), "---server-share-app--", "one backslash goes, the other is a dash");
    assert_eq!(project_folder(Path::new(r"\Users\me\app")), "--Users-me-app--");
}

#[test]
fn a_path_that_does_not_begin_with_a_slash_keeps_all_of_itself() {
    assert_eq!(project_folder(Path::new(r"C:\Users\me\app")), "--C--Users-me-app--");
    assert_eq!(project_folder(Path::new("work/app")), "--work-app--");
    assert_eq!(project_folder(Path::new("/")), "----", "the root alone is the empty name between the dashes");
}
