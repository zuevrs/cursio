//! The link to a file on the host of the remote (`remote_link.rs`): which commit or branch it names, what stops a link for a project with no remote or a remote on a host that is not
//! known, and that no secret of an address reaches the words. Real repositories made for the test, with the remote-tracking refs that a fetch would have written made by hand: nothing here
//! reaches a network.

use super::remote_link::{NoLink, file_link};
use super::tests::Place;
use super::*;
use std::path::PathBuf;

/// A project of one commit with `src/a.txt` and `docs/a b.md` in it, whose remote is `address` and has that commit on `main`, with the branch following it.
fn pushed(place: &Place, address: &str) -> (PathBuf, Oid) {
    let repo = place.repo("r");
    place.write(&repo, "src/a.txt", "1\n2\n3\n4\n5\n6\n");
    place.write(&repo, "docs/a b.md", "words\n");
    let oid = place.save(&repo, "first");
    place.git(&repo, &["remote", "add", "origin", address]);
    place.git(&repo, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    place.git(&repo, &["config", "branch.main.remote", "origin"]);
    place.git(&repo, &["config", "branch.main.merge", "refs/heads/main"]);
    (repo, oid)
}

fn origin() -> String {
    "origin".to_string()
}

#[test]
fn a_file_the_remote_has_is_linked_by_the_commit_the_folder_is_on_and_by_its_lines() {
    let Some(place) = Place::new("link_commit") else { return };
    let (repo, oid) = pushed(&place, "git@github.com:zuevrs/cursio.git");
    assert_eq!(file_link(&repo, "src/a.txt", None).unwrap(), format!("https://github.com/zuevrs/cursio/blob/{oid}/src/a.txt"));
    assert_eq!(file_link(&repo, "src/a.txt", Some((2, 4))).unwrap(), format!("https://github.com/zuevrs/cursio/blob/{oid}/src/a.txt#L2-L4"));
    assert_eq!(file_link(&repo, "./src//a.txt", Some((6, 6))).unwrap(), format!("https://github.com/zuevrs/cursio/blob/{oid}/src/a.txt#L6"));
    // A name with a space in it stays one path.
    assert_eq!(file_link(&repo, "docs/a b.md", None).unwrap(), format!("https://github.com/zuevrs/cursio/blob/{oid}/docs/a%20b.md"));
}

#[test]
fn a_commit_the_remote_has_not_got_is_linked_by_the_branch_that_the_folder_follows() {
    let Some(place) = Place::new("link_branch") else { return };
    let (repo, _) = pushed(&place, "https://gitlab.com/group/project.git");
    place.write(&repo, "src/a.txt", "1\n2\n3\n4\n5\n6\n7\n");
    place.save(&repo, "second, not pushed");
    // The commit is not on the remote, so a link to it would be a page that is not found: the branch is what the page has.
    assert_eq!(file_link(&repo, "src/a.txt", Some((7, 7))).unwrap(), "https://gitlab.com/group/project/-/blob/main/src/a.txt#L7");
}

#[test]
fn a_branch_that_follows_nothing_goes_by_the_branch_the_remote_points_at_and_is_told_when_there_is_none() {
    let Some(place) = Place::new("link_head") else { return };
    let (repo, _) = pushed(&place, "https://github.com/o/r.git");
    place.git(&repo, &["checkout", "-q", "-b", "feature"]);
    place.write(&repo, "src/a.txt", "changed\n");
    place.save(&repo, "on a branch of its own");
    // Nothing is known of which branch the remote points at yet.
    assert_eq!(file_link(&repo, "src/a.txt", None).unwrap_err(), NoLink::NotFetched { remote: origin() });
    // After a fetch has told it, that branch is the page.
    place.git(&repo, &["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main"]);
    assert_eq!(file_link(&repo, "src/a.txt", None).unwrap(), "https://github.com/o/r/blob/main/src/a.txt");
}

#[test]
fn a_file_that_is_not_on_the_remote_yet_is_told_and_no_dead_link_is_made() {
    let Some(place) = Place::new("link_new") else { return };
    let (repo, _) = pushed(&place, "https://github.com/o/r.git");
    // A file that was committed here only, one that is not committed at all, and one that is not there.
    place.write(&repo, "new.txt", "new\n");
    place.save(&repo, "a file that the remote does not have");
    place.write(&repo, "loose.txt", "loose\n");
    for name in ["new.txt", "loose.txt", "missing.txt"] {
        assert_eq!(file_link(&repo, name, None).unwrap_err(), NoLink::NotThere, "{name}");
    }
}

#[test]
fn a_project_with_no_remote_and_a_host_that_is_not_known_are_told_and_the_address_is_never_said() {
    let Some(place) = Place::new("link_none") else { return };
    let repo = place.repo("none");
    place.write(&repo, "a.txt", "a\n");
    place.save(&repo, "first");
    assert_eq!(file_link(&repo, "a.txt", None).unwrap_err(), NoLink::NoRemote);

    // A host that is not one of the four, and an address that has a token in it: the remote is named by what git calls it.
    place.git(&repo, &["remote", "add", "origin", "https://zuevrs:ghp_secret123@git.example.com/a/b.git"]);
    let stopped = file_link(&repo, "a.txt", None).unwrap_err();
    assert_eq!(stopped, NoLink::Unknown { remote: origin() });
    let said = stopped.words();
    assert!(!said.contains("secret") && !said.contains("example.com"), "{said}");
    // A path that is on the disk is no host either.
    place.git(&repo, &["remote", "set-url", "origin", "/srv/git/b.git"]);
    assert_eq!(file_link(&repo, "a.txt", None).unwrap_err(), NoLink::Unknown { remote: origin() });
}

#[test]
fn a_remote_that_is_not_called_origin_is_the_one_there_is_and_a_head_that_is_no_branch_goes_by_its_commit() {
    let Some(place) = Place::new("link_other") else { return };
    let repo = place.repo("other");
    place.write(&repo, "a.txt", "a\n");
    let oid = place.save(&repo, "first");
    place.git(&repo, &["remote", "add", "up", "ssh://git@codeberg.org/o/r.git"]);
    place.git(&repo, &["update-ref", "refs/remotes/up/main", "HEAD"]);
    place.git(&repo, &["checkout", "-q", "--detach"]);
    assert_eq!(file_link(&repo, "a.txt", Some((1, 1))).unwrap(), format!("https://codeberg.org/o/r/src/commit/{oid}/a.txt#L1"));
}

#[test]
fn a_folder_of_the_project_inside_the_working_tree_of_git_is_linked_from_the_top() {
    let Some(place) = Place::new("link_inside") else { return };
    let (repo, oid) = pushed(&place, "https://github.com/o/r.git");
    // `src` is the folder of the project: its file is `a.txt`, and the host has it as `src/a.txt`.
    assert_eq!(file_link(&repo.join("src"), "a.txt", Some((2, 2))).unwrap(), format!("https://github.com/o/r/blob/{oid}/src/a.txt#L2"));
}

#[test]
fn a_path_that_is_not_a_file_of_the_project_and_a_remote_that_is_named_like_an_option_are_never_given_to_git() {
    let Some(place) = Place::new("link_hostile") else { return };
    let (repo, _) = pushed(&place, "https://github.com/o/r.git");
    for bad in ["", "../a.txt", "/etc/passwd", "-a.txt", "src/../../a"] {
        assert!(matches!(file_link(&repo, bad, None), Err(NoLink::Git(Error::BadPath { .. }))), "{bad:?}");
    }
    // A remote whose name begins with a dash (only a config file can make one) is left out of the choice, so the project reads as having none.
    let lone = place.repo("lone");
    place.write(&lone, "a.txt", "a\n");
    place.save(&lone, "first");
    place.git(&lone, &["config", "remote.-x.url", "https://github.com/o/r.git"]);
    assert_eq!(file_link(&lone, "a.txt", None).unwrap_err(), NoLink::NoRemote);
}

#[test]
fn a_folder_that_is_no_project_and_a_project_with_no_commit_are_told() {
    let Some(place) = Place::new("link_empty") else { return };
    let fresh = place.repo("fresh");
    place.git(&fresh, &["remote", "add", "origin", "https://github.com/o/r.git"]);
    assert_eq!(file_link(&fresh, "a.txt", None).unwrap_err(), NoLink::NoCommit);
    let nothing = place.dir.join("not-a-project");
    std::fs::create_dir_all(&nothing).unwrap();
    assert!(file_link(&nothing, "a.txt", None).is_err());
    assert_eq!(file_link(&place.dir.join("no-such-folder"), "a.txt", None).unwrap_err(), NoLink::Git(Error::NotARepo));
}
