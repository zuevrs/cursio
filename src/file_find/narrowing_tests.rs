//! The search that keeps what went with the words typed before (`Narrowing`) finds what the search of the whole list finds, at every key of a person's typing (a letter more, a Backspace, another word, the
//! first word taken off), and a key that adds a letter looks only at the paths that went with the words before it, not at the whole list. The search of the whole list is the thing it is held to.

use super::search_tests::paths;
use super::*;
use crate::testkit::mutate::Rng;
use std::sync::Arc;

/// Pieces of what a person types: letters of the names in the list, a letter of another alphabet, a slash, a dot.
const KEYS: &[&str] = &["a", "e", "s", "m", "r", "x", "w", "т", "ё", "/", ".", "ma", "src", "Mo"];

/// The words as they stand after each key of `steps` keys: a letter or two typed, the last letter taken back, another word begun, the first word taken off.
fn typing(seed: u64, steps: usize) -> Vec<String> {
    let mut rng = Rng::new(seed);
    let mut now = String::new();
    let mut out = Vec::new();
    for _ in 0..steps {
        match rng.below(7) {
            0..=3 => now.push_str(KEYS[rng.below(KEYS.len())]),
            4 => {
                now.pop();
            }
            5 => {
                now.push(' ');
                now.push_str(KEYS[rng.below(KEYS.len())]);
            }
            _ => match now.find(' ') {
                Some(at) => now = now[at + 1..].to_string(),
                None => now.clear(),
            },
        }
        out.push(now.clone());
    }
    out
}

fn kept_for(list: &Arc<Vec<String>>) -> Narrowing {
    let mut narrowing = Narrowing::default();
    narrowing.is_for(list);
    narrowing
}

#[test]
fn the_search_that_keeps_the_last_words_finds_what_the_search_of_the_whole_list_does_at_every_key() {
    for seed in 1..=4u64 {
        let list = Arc::new(paths(seed, 2500));
        let mut narrowing = kept_for(&list);
        for query in typing(seed * 7, 180) {
            for most in [1usize, 7, 40] {
                assert_eq!(narrowing.find_counted(&list, &query, most), find_counted(&list, &query, most), "seed {seed}, query {query:?}, most {most}");
            }
        }
    }
}

#[test]
fn a_list_long_enough_to_be_trimmed_on_the_way_is_found_in_the_same_order_when_narrowed() {
    // Many paths of one score among them, and more of them than are kept before the ones behind are let go (`TRIM_AT`).
    let list = Arc::new(paths(31, 9000));
    let mut narrowing = kept_for(&list);
    for query in ["e", "es", "esr", "esrc", "es", "s", "sr", "src", "src m", "src ma", "ma", "т", "тe", "ёж"] {
        for most in [7usize, 300] {
            assert_eq!(narrowing.find_counted(&list, query, most), find_counted(&list, query, most), "query {query:?}, most {most}");
        }
    }
}

#[test]
fn a_key_that_adds_a_letter_looks_only_at_the_paths_that_went_with_the_words_before() {
    let list = Arc::new(paths(5, 3000));
    let mut narrowing = kept_for(&list);
    let one = narrowing.find_counted(&list, "s", 40);
    assert_eq!(narrowing.scored(), list.len(), "the first word is looked for in the whole list");
    let two = narrowing.find_counted(&list, "sr", 40);
    assert_eq!(narrowing.scored(), one.1, "the next key scores the paths that went with `s` and no others");
    assert!(narrowing.scored() < list.len(), "and those are fewer than the list");
    narrowing.find_counted(&list, "src", 40);
    assert_eq!(narrowing.scored(), two.1, "the key after it scores the paths that went with `sr`");
    // A Backspace that comes back to words that were searched for, with the same number of rows, scores no path at all.
    assert_eq!(narrowing.find_counted(&list, "sr", 40), two);
    assert_eq!(narrowing.scored(), 0);
    // With another number of rows it is not the same answer, and it scores the paths that went with those words and no others.
    let more = narrowing.find_counted(&list, "sr", 400);
    assert_eq!(more, find_counted(&list, "sr", 400));
    assert_eq!(narrowing.scored(), two.1);
}

#[test]
fn a_second_word_is_looked_for_among_the_paths_that_went_with_the_first_and_a_word_that_is_not_a_longer_one_in_the_whole_list() {
    let list = Arc::new(paths(6, 3000));
    let mut narrowing = kept_for(&list);
    let src = narrowing.find_counted(&list, "src", 40);
    let both = narrowing.find_counted(&list, "src ma", 40);
    assert_eq!(narrowing.scored(), src.1, "`src ma` can only go with the paths that went with `src`");
    assert_eq!(both, find_counted(&list, "src ma", 40));
    // `lib` is not in `src`, so the paths that went with `src` say nothing of the paths that go with it.
    let lib = narrowing.find_counted(&list, "lib", 40);
    assert_eq!(narrowing.scored(), list.len(), "a word that is none of the words before, or a longer one, is looked for in the whole list");
    assert_eq!(lib, find_counted(&list, "lib", 40));
    // Taking the first word off leaves the second, which is no longer than anything that was searched: the whole list again.
    let alone = narrowing.find_counted(&list, "ma", 40);
    assert_eq!(alone, find_counted(&list, "ma", 40));
}

#[test]
fn what_was_kept_is_let_go_when_the_list_is_another_one_of_the_same_length() {
    let list = Arc::new(paths(7, 2000));
    let other: Arc<Vec<String>> = Arc::new(list.iter().rev().cloned().collect());
    let mut narrowing = kept_for(&list);
    narrowing.find_counted(&list, "s", 40);
    narrowing.find_counted(&list, "sr", 40);
    narrowing.is_for(&other);
    let found = narrowing.find_counted(&other, "sr", 40);
    assert_eq!(narrowing.scored(), other.len(), "the other list is looked at whole");
    assert_eq!(found, find_counted(&other, "sr", 40), "and its own paths are what is found");
    // The same list told again keeps what was kept.
    narrowing.is_for(&other);
    narrowing.find_counted(&other, "src", 40);
    assert!(narrowing.scored() < other.len());
}

#[test]
fn a_list_that_was_let_go_is_not_taken_for_the_next_one_that_is_as_long() {
    let list = Arc::new(paths(8, 1500));
    let length = list.len();
    let mut narrowing = kept_for(&list);
    narrowing.find_counted(&list, "r", 40);
    drop(list);
    // A list that was made after the first was let go, as long as it was and put where it was: the places that went with `r` in the first are no places of this one.
    let next: Arc<Vec<String>> = Arc::new((0..length).map(|at| format!("new/{at}.rs")).collect());
    narrowing.is_for(&next);
    assert_eq!(narrowing.find_counted(&next, "rs", 40), find_counted(&next, "rs", 40));
    assert_eq!(narrowing.scored(), length);
}

#[test]
fn a_search_that_was_not_told_its_list_keeps_nothing_and_looks_at_all_of_it() {
    let list = paths(9, 1200);
    let mut narrowing = Narrowing::default();
    for query in ["s", "sr", "src"] {
        assert_eq!(narrowing.find_counted(&list, query, 40), find_counted(&list, query, 40));
        assert_eq!(narrowing.scored(), list.len());
    }
    // And a slice that is not as long as the list that it was told is looked at whole as well.
    let told = Arc::new(list.clone());
    narrowing.is_for(&told);
    narrowing.find_counted(&told, "s", 40);
    let shorter = &list[..list.len() / 2];
    assert_eq!(narrowing.find_counted(shorter, "sr", 40), find_counted(shorter, "sr", 40));
    assert_eq!(narrowing.scored(), shorter.len());
}

#[test]
fn nothing_typed_finds_nothing_and_scores_nothing() {
    let list = Arc::new(paths(10, 500));
    let mut narrowing = kept_for(&list);
    for query in ["", "   ", "\t"] {
        assert_eq!(narrowing.find_counted(&list, query, 40), (Vec::new(), 0));
        assert_eq!(narrowing.scored(), 0);
    }
}

#[test]
fn files_worked_on_lately_stand_first_when_the_search_is_narrowed_as_they_do_when_it_is_not() {
    let list = Arc::new(paths(11, 2500));
    let recent = vec![list[3].clone(), list[40].clone(), "outside/notes.md".to_string(), list[900].clone()];
    let mut narrowing = kept_for(&list);
    for query in typing(77, 120) {
        let kept = find_recent_first_by(&list, &recent, &query, 12, |query, most| narrowing.find(&list, query, most));
        assert_eq!(kept, find_recent_first(&list, &recent, &query, 12), "query {query:?}");
    }
}
