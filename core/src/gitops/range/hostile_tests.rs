//! A base that is refused is told by the first of its letters, as the other readers tell a name: where it came from may have given a book, and the book is no place for a person's eyes.

use super::*;
use crate::gitops::tests::Place;

/// The name in a refusal; anything else is a fault of the test.
fn name_told<T: std::fmt::Debug>(result: Result<T, Error>) -> String {
    match result {
        Err(Error::BadName { name }) => name,
        other => panic!("a refusal of the name was expected: {other:?}"),
    }
}

#[test]
fn a_base_that_is_refused_is_told_by_the_first_of_its_letters_and_not_by_all_of_them() {
    let Some(place) = Place::new("range-long-name") else { return };
    let project = place.repo("project");
    place.write(&project, "a.txt", "a\n");
    place.save(&project, "first");
    // A name that no branch can have, and a name that a branch could have and none has: each as long as a book.
    for base in [format!("-{}", "x".repeat(5_000)), "y".repeat(5_000)] {
        for told in [
            name_told(branch_diff(&project, &base)),
            name_told(branch_commits(&project, &base, 5)),
            name_told(base_subjects(&project, &base, 5)),
        ] {
            assert!(told.chars().count() <= 200, "{} letters of a refused name were told", told.chars().count());
            assert!(base.starts_with(&told), "what is told is where the name begins");
        }
    }
}

#[test]
fn a_base_of_a_few_letters_that_is_refused_is_told_whole() {
    let Some(place) = Place::new("range-short-name") else { return };
    let project = place.repo("project");
    place.write(&project, "a.txt", "a\n");
    place.save(&project, "first");
    for base in ["-nope", "nope", "no/such/branch"] {
        assert_eq!(name_told(branch_diff(&project, base)), base);
        assert_eq!(name_told(branch_commits(&project, base, 5)), base);
        assert_eq!(name_told(base_subjects(&project, base, 5)), base);
    }
}
