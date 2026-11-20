//! A stash is named by the hash of its commit, but `git stash apply` and `git stash drop` are given a place in the list (`stash@{N}`), which moves when another program
//! makes a stash or throws one away. The place that was read a moment ago must never be what is used when the list has moved since: the stash that is put back or thrown
//! away is the one that was asked for (a stash that was thrown away by mistake is a person's changes lost).

use super::*;
use crate::gitops::tests::Place;
use std::path::{Path, PathBuf};

/// A project with a stash for each of these words, the first made first, so that the list has the last of them on top.
fn stashed(place: &Place, words: &[&str]) -> PathBuf {
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "base\n");
    place.save(&repo, "Start");
    for &word in words {
        place.write(&repo, "a.txt", &format!("{word}\n"));
        save(&repo, Some(word), true).unwrap();
    }
    repo
}

/// The stash of these words, as the list has it now.
fn found(repo: &Path, words: &str) -> Stash {
    stashes(repo).unwrap().into_iter().find(|stash| stash.title() == words).unwrap_or_else(|| panic!("a stash of {words}"))
}

#[test]
fn the_changes_that_are_put_back_are_those_of_the_stash_that_was_found_though_the_list_moved_after_it_was_read() {
    let Some(place) = Place::new("stash_race_apply") else { return };
    let repo = stashed(&place, &["first", "second"]);
    // The stash is found at its place in the list: the second of two.
    let first = found(&repo, "first");
    assert_eq!(first.index, 1);
    // Another program makes a stash before the call that uses the place: the list is third, second, first now.
    place.write(&repo, "a.txt", "third\n");
    save(&repo, Some("third"), true).unwrap();

    apply_found(&repo, &first).unwrap();
    assert_eq!(std::fs::read_to_string(repo.join("a.txt")).unwrap(), "first\n", "the changes of the stash that was asked for, and not of the one at its old place");
}

#[test]
fn the_stash_that_is_thrown_away_is_the_one_that_was_found_though_the_list_moved_after_it_was_read() {
    let Some(place) = Place::new("stash_race_drop") else { return };
    let repo = stashed(&place, &["first", "second"]);
    let first = found(&repo, "first");
    assert_eq!(first.index, 1);
    place.write(&repo, "a.txt", "third\n");
    save(&repo, Some("third"), true).unwrap();

    drop_found(&repo, &first).unwrap();
    let left: Vec<String> = stashes(&repo).unwrap().iter().map(Stash::title).collect();
    assert_eq!(left, ["third", "second"], "the one that was asked for is gone, and the others are as they were");
}

#[test]
fn a_stash_that_git_dropped_by_the_place_when_the_list_had_moved_is_put_back_and_the_call_is_busy() {
    let Some(place) = Place::new("stash_race_restore") else { return };
    let repo = stashed(&place, &["first", "second", "third"]);
    // The list is third, second, first. A call is told the place of `first` as it was before another program moved the list: that place has `second` now.
    let (first, second) = (found(&repo, "first"), found(&repo, "second"));
    assert_eq!(drop_at(&repo, second.index, &first.oid), Err(Error::Busy));
    let mut left: Vec<String> = stashes(&repo).unwrap().iter().map(Stash::title).collect();
    left.sort();
    assert_eq!(left, ["first", "second", "third"], "nothing is lost: the stash that git dropped by the place is back");
    // And it is whole: its changes are the ones it was made with.
    apply_found(&repo, &found(&repo, "second")).unwrap();
    assert_eq!(std::fs::read_to_string(repo.join("a.txt")).unwrap(), "second\n");
}

#[test]
fn the_hash_of_what_git_dropped_is_read_from_its_words_and_a_git_that_says_none_has_none() {
    let oid = "0123456789abcdef0123456789abcdef01234567";
    assert_eq!(dropped_hash(&format!("Dropped refs/stash@{{1}} ({oid})\n")), Some(oid));
    for said in ["", "Dropped refs/stash@{1}\n", "Dropped refs/stash@{1} (abc)\n", "Dropped refs/stash@{1} (zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz)\n"] {
        assert_eq!(dropped_hash(said), None, "{said:?}");
    }
}
