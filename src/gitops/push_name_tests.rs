//! The name that a branch is sent under, and what it follows after: its own, whatever it followed. A branch made from the project's `main` the usual way (`git switch -c fix origin/main`)
//! follows `main` and is sent as `fix`, and never into `main` (git's own `push.default = simple` refuses it, and a push of Cursio's takes the other way that git offers: the branch's own
//! name). Real repositories made for the test; nothing reaches a network.

use super::tests::Place;
use super::*;

#[test]
fn a_branch_that_follows_another_name_is_sent_under_its_own_and_follows_that_afterwards() {
    let Some(place) = Place::new("push_own_name") else { return };
    let project = place.bare("project.git");
    let repo = place.repo("work");
    place.git(&repo, &["remote", "add", "origin", &project.display().to_string()]);
    place.write(&repo, "a.txt", "one\n");
    place.save(&repo, "one");
    push(&repo, true).unwrap();
    let project_main = place.git(&project, &["rev-parse", "main"]);

    // Work begins on a branch of its own that follows the project's `main`.
    place.git(&repo, &["checkout", "-q", "-b", "fix", "origin/main"]);
    place.write(&repo, "b.txt", "two\n");
    place.save(&repo, "two");
    let branch = status(&repo).unwrap().branch;
    assert_eq!((branch.upstream.as_deref(), branch.ahead), (Some("origin/main"), 1), "it follows main and has one commit of its own");
    assert_eq!(branch.push_target().as_deref(), Some("origin/fix"), "what a person is told before it goes");

    let pushed = push(&repo, false).unwrap();
    assert_eq!((pushed.remote.as_str(), pushed.branch.as_str(), pushed.up_to_date, pushed.follows_now), ("origin", "fix", false, true));
    assert_eq!(place.git(&project, &["rev-parse", "fix"]), place.git(&repo, &["rev-parse", "HEAD"]), "the project has the branch under its own name");
    assert_eq!(place.git(&project, &["rev-parse", "main"]), project_main, "and its own main is as it was: nothing went into it");
    let branch = status(&repo).unwrap().branch;
    assert_eq!((branch.upstream.as_deref(), branch.ahead, branch.behind), (Some("origin/fix"), 0, 0), "it follows what it was sent to, so nothing is left that is not pushed");

    // The next push goes where the branch follows now, and says nothing new to send; one more commit goes there too.
    let again = push(&repo, false).unwrap();
    assert!(again.up_to_date && !again.follows_now, "{again:?}");
    place.write(&repo, "c.txt", "three\n");
    place.save(&repo, "three");
    let more = push(&repo, false).unwrap();
    assert_eq!((more.branch.as_str(), more.up_to_date, more.follows_now), ("fix", false, false));
    assert_eq!(place.git(&project, &["rev-parse", "fix"]), place.git(&repo, &["rev-parse", "HEAD"]));
    assert_eq!(place.git(&project, &["rev-parse", "main"]), project_main, "the project's main is still as it was");
}

#[test]
fn a_branch_that_follows_its_own_name_goes_there_and_is_not_made_to_follow_again() {
    let Some(place) = Place::new("push_same_name") else { return };
    let project = place.bare("project.git");
    let repo = place.repo("work");
    place.git(&repo, &["remote", "add", "origin", &project.display().to_string()]);
    place.write(&repo, "a.txt", "one\n");
    place.save(&repo, "one");
    let first = push(&repo, true).unwrap();
    assert_eq!((first.branch.as_str(), first.follows_now), ("main", true), "the first push makes it follow");
    place.write(&repo, "b.txt", "two\n");
    place.save(&repo, "two");
    let next = push(&repo, false).unwrap();
    assert_eq!((next.branch.as_str(), next.up_to_date, next.follows_now), ("main", false, false), "the name is the same: it goes where it follows and follows what it did");
    assert_eq!(place.git(&project, &["rev-parse", "main"]), place.git(&repo, &["rev-parse", "HEAD"]));
}

#[test]
fn the_target_that_a_branch_is_told_to_go_to_is_the_followed_remote_and_its_own_name() {
    let branch = |name: Option<&str>, upstream: Option<&str>| Branch { name: name.map(str::to_string), upstream: upstream.map(str::to_string), ..Branch::default() };
    assert_eq!(branch(Some("fix"), Some("origin/main")).push_target().as_deref(), Some("origin/fix"));
    assert_eq!(branch(Some("main"), Some("origin/main")).push_target().as_deref(), Some("origin/main"), "the same name is where it goes all the same");
    assert_eq!(branch(Some("feature/x"), Some("upstream/feature/y")).push_target().as_deref(), Some("upstream/feature/x"), "a slash in the name of the branch is not the end of the remote's");
    assert_eq!(branch(Some("fix"), None).push_target(), None, "a branch that follows nothing has no remote that is sure before its first push");
    assert_eq!(branch(None, Some("origin/main")).push_target(), None, "a head that is on no branch is pushed to no name");
}
