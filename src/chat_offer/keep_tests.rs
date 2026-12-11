//! The `@` list of a field whose searches keep what went with the words typed before (`Keep`) offers what the list of a field that keeps nothing does, at every key of a person's typing, for the files, the
//! folders (`folder:`) and the files that the Thread worked on last, and the keys that add a letter look at fewer paths than the whole list.

use super::*;
use crate::file_find::Narrowing;
use crate::testkit::mutate::Rng;
use std::cell::RefCell;
use std::sync::Arc;

/// The words as they stand after each key: letters of the names, a word begun after a space, the last letter taken back, `folder:` put before them, the first word taken off.
fn typing(seed: u64, steps: usize) -> Vec<String> {
    let mut rng = Rng::new(seed);
    let keys = ["a", "e", "s", "m", "r", "x", "ma", "src", "lib", "mo"];
    let mut now = String::new();
    let mut out = Vec::new();
    for _ in 0..steps {
        match rng.below(8) {
            0..=3 => now.push_str(keys[rng.below(keys.len())]),
            4 => {
                now.pop();
            }
            5 => {
                now.push(' ');
                now.push_str(keys[rng.below(keys.len())]);
            }
            6 => {
                if now.starts_with("folder:") {
                    now = now["folder:".len()..].to_string();
                } else {
                    now = format!("folder:{now}");
                }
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

#[test]
fn a_field_that_keeps_the_last_words_offers_what_a_field_that_keeps_nothing_does_at_every_key() {
    for seed in 1..=3u64 {
        let files = Arc::new(crate::file_find::search_tests::paths(seed, 1500));
        let folders = Arc::new(crate::file_find::search_tests::paths(seed + 100, 300));
        let recent: Vec<String> = files.iter().step_by(97).take(6).cloned().collect();
        let (kept_files, kept_folders) = (RefCell::new(Narrowing::default()), RefCell::new(Narrowing::default()));
        kept_files.borrow_mut().is_for(&files);
        kept_folders.borrow_mut().is_for(&folders);
        for typed in typing(seed * 11, 160) {
            let sources = Sources { files: &files, folders: &folders, recent: &recent, ..Sources::default() };
            let keep = Keep { files: Some(&kept_files), folders: Some(&kept_folders) };
            assert_eq!(mentions_kept(&sources, &typed, 8, keep), mentions(&sources, &typed, 8), "seed {seed}, typed {typed:?}");
        }
    }
}

#[test]
fn the_files_that_went_with_the_words_before_are_the_only_ones_looked_at_when_a_letter_is_added() {
    let files = Arc::new(crate::file_find::search_tests::paths(5, 4000));
    let kept = RefCell::new(Narrowing::default());
    kept.borrow_mut().is_for(&files);
    let sources = Sources { files: &files, ..Sources::default() };
    let keep = Keep { files: Some(&kept), folders: None };
    mentions_kept(&sources, "m", 8, keep);
    let whole = kept.borrow().scored();
    assert_eq!(whole, files.len(), "the first word was looked for in every path");
    mentions_kept(&sources, "ma", 8, keep);
    let narrowed = kept.borrow().scored();
    assert!(narrowed > 0 && narrowed < whole, "the word that went on was looked for among the {narrowed} paths that the first went with, not the {whole}");
}
