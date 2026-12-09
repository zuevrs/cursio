//! Where a push goes when the project pulls from one remote and pushes to another: `branch.NAME.pushRemote` and `remote.pushDefault` name the fork, and a branch that follows the project's
//! `main` goes to the fork under its own name, and not into a `main` that the fork has not got. Real repositories made for the test; nothing reaches a network.

use super::tests::Place;
use super::*;
use std::path::PathBuf;

/// A project (`origin`) and a fork of it (`fork`), a folder whose `main` was published to the project, and a branch `feature` made from the project's `main` the usual way, so that it follows it
/// and has a commit of its own.
fn made_for_a_fork(place: &Place) -> (PathBuf, PathBuf, PathBuf) {
    let project = place.bare("project.git");
    let fork = place.bare("fork.git");
    let repo = place.repo("work");
    place.git(&repo, &["remote", "add", "origin", &project.display().to_string()]);
    place.git(&repo, &["remote", "add", "fork", &fork.display().to_string()]);
    place.write(&repo, "a.txt", "one\n");
    place.save(&repo, "one");
    push(&repo, true).unwrap();
    place.git(&repo, &["checkout", "-q", "-b", "feature", "origin/main"]);
    assert_eq!(status(&repo).unwrap().branch.upstream.as_deref(), Some("origin/main"), "it follows the project's main");
    place.write(&repo, "b.txt", "two\n");
    place.save(&repo, "two");
    (project, fork, repo)
}

#[test]
fn a_branch_that_pulls_from_the_project_and_pushes_to_a_fork_goes_to_the_fork_under_its_own_name() {
    let Some(place) = Place::new("push_fork") else { return };
    let (project, fork, repo) = made_for_a_fork(&place);
    let project_main = place.git(&project, &["rev-parse", "main"]);

    // The project's setting for pushes names the fork.
    place.git(&repo, &["config", "remote.pushDefault", "fork"]);
    let pushed = push(&repo, false).unwrap();
    assert_eq!((pushed.remote.as_str(), pushed.branch.as_str()), ("fork", "feature"));
    assert_eq!(place.git(&fork, &["rev-parse", "feature"]), place.git(&repo, &["rev-parse", "HEAD"]), "the fork has the branch");
    assert_eq!(place.git(&project, &["rev-parse", "main"]), project_main, "the project's main is as it was");
    assert_eq!(place.git(&project, &["branch", "--list", "feature"]), "", "the project has no branch of this one");
    assert_eq!(status(&repo).unwrap().branch.upstream.as_deref(), Some("origin/main"), "it still pulls from where it did");
    assert!(push(&repo, false).unwrap().up_to_date, "a second push has nothing new to send");

    // The branch's own setting wins over the project's: the project's says a remote that is not the fork, the branch says the fork.
    place.git(&repo, &["config", "remote.pushDefault", "origin"]);
    place.git(&repo, &["config", "branch.feature.pushRemote", "fork"]);
    place.write(&repo, "c.txt", "three\n");
    place.save(&repo, "three");
    let again = push(&repo, false).unwrap();
    assert_eq!((again.remote.as_str(), again.branch.as_str()), ("fork", "feature"));
    assert_eq!(place.git(&fork, &["rev-parse", "feature"]), place.git(&repo, &["rev-parse", "HEAD"]));
    assert_eq!(place.git(&project, &["rev-parse", "main"]), project_main, "the project's main is still as it was");
    assert_eq!(place.git(&project, &["branch", "--list", "feature"]), "");
}

#[test]
fn a_branch_that_follows_nothing_is_published_to_the_remote_that_pushes_go_to_and_follows_it() {
    let Some(place) = Place::new("push_fork_first") else { return };
    let (project, fork, repo) = made_for_a_fork(&place);
    place.git(&repo, &["config", "remote.pushDefault", "fork"]);
    // A branch made from this folder's own commit follows nothing: the first push is the one that makes it follow, and it follows what it was sent to.
    place.git(&repo, &["checkout", "-q", "-b", "other"]);
    place.write(&repo, "d.txt", "four\n");
    place.save(&repo, "four");
    assert_eq!(push(&repo, false), Err(Error::NoUpstream));
    let first = push(&repo, true).unwrap();
    assert_eq!((first.remote.as_str(), first.branch.as_str()), ("fork", "other"));
    assert_eq!(status(&repo).unwrap().branch.upstream.as_deref(), Some("fork/other"));
    assert_eq!(place.git(&fork, &["rev-parse", "other"]), place.git(&repo, &["rev-parse", "HEAD"]));
    assert_eq!(place.git(&project, &["branch", "--list", "other"]), "", "the project got nothing");
}
