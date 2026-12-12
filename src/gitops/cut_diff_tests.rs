//! A change that is longer than what a read of git's words is given (`MOST`) comes as the first part of it, and its text says so by what it is: the last hunk has fewer lines than its head
//! says (`Diff::is_cut`). Checked on a real repository, so that the head of a card never claims a cut that a read to the end did not make, nor misses the one that it did.

use super::tests::Place;
use super::*;
use crate::diff;

/// The three words of who made a commit: a machine that runs the tests has none of its own.
const WHO: [&str; 4] = ["-c", "user.name=Proof", "-c", "user.email=proof@example.com"];

/// `count` lines of 38 bytes each.
fn lines_of(count: usize) -> String {
    (0..count).map(|number| format!("line {number:0>32}\n")).collect()
}

#[test]
fn a_change_longer_than_the_read_ends_inside_its_last_hunk_and_one_that_fits_does_not() {
    let Some(place) = Place::new("cutdiff") else { return };
    let repo = place.repo("logs");
    place.write(&repo, "big.log", "start\n");
    place.write(&repo, "small.log", "start\n");
    place.git(&repo, &["add", "-A"]);
    let mut commit = WHO.to_vec();
    commit.extend(["commit", "-q", "-m", "first"]);
    place.git(&repo, &commit);

    // A hundred and twenty thousand lines of 38 bytes are more than the 4 MiB that a read is given; a thousand are not.
    let many = 120_000;
    place.write(&repo, "big.log", &format!("start\n{}", lines_of(many)));
    place.write(&repo, "small.log", &format!("start\n{}", lines_of(1000)));

    let big = diff::parse(&diff_text(&repo, "big.log", Scope::Unstaged).unwrap());
    assert!(big.is_cut(), "the first {} lines are all of it", big.counts().0);
    let (shown, _) = big.counts();
    assert!(shown > 0 && shown < many, "{shown} of {many}");
    let said = big.cut_at(Some(&diff::Count { added: many, removed: 0, binary: false }));
    assert_eq!(said, Some((shown, many)));

    let small = diff::parse(&diff_text(&repo, "small.log", Scope::Unstaged).unwrap());
    assert!(!small.is_cut());
    assert_eq!(small.counts(), (1000, 0));
    assert_eq!(small.cut_at(Some(&diff::Count { added: 1000, removed: 0, binary: false })), None);
}
