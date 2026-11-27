//! The `status` that the window asks for anyway is timed for the line of Settings that says git is slow (`git_pace`): an answer of a repository that has an index is one more sample.

use super::tests::Place;
use super::*;

#[test]
fn a_status_that_is_answered_is_one_sample_of_the_pace_of_git_when_the_repository_has_an_index() {
    let Some(place) = Place::new("pace") else { return };
    let repo = place.repo("one");
    place.write(&repo, "a.txt", "a\n");
    place.git(&repo, &["add", "-A"]);
    let before = crate::git_pace::seen_here();
    status(&repo).unwrap();
    assert_eq!(crate::git_pace::seen_here(), before + 1, "an index of one file is one sample");
    status(&repo).unwrap();
    assert_eq!(crate::git_pace::seen_here(), before + 2, "and each answer is another");
}
