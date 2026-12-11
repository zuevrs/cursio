//! What `@` offers in a project of three hundred thousand files: the files nearest to the root when nothing is typed after it, and the folders of the files, are what they were before they
//! were made to cost one pass over the list (no path copied to be compared, no folder copied until it is known once), and the one file that a word names in all that list is the first.
//! The old ways are kept below word for word as the things to be held to.

use super::*;
use crate::file_find::search_tests::paths;
use crate::testkit::mutate::Rng;

fn old_nearest(list: &[String], most: usize) -> Vec<String> {
    let mut near: Vec<&String> = list.iter().collect();
    near.sort_by_key(|path| (path.matches('/').count(), path.len(), path.to_string()));
    near.into_iter().take(most).cloned().collect()
}

fn old_folders_of(files: &[String]) -> Vec<String> {
    let mut seen = std::collections::BTreeSet::new();
    for file in files {
        let mut at = 0;
        while let Some(slash) = file[at..].find('/') {
            at += slash;
            seen.insert(file[..at].to_string());
            at += 1;
        }
    }
    let mut out: Vec<String> = seen.into_iter().filter(|folder| !folder.is_empty()).collect();
    out.sort_by_key(|folder| (folder.matches('/').count(), folder.len()));
    out
}

fn paths_of(rows: Vec<Offer>) -> Vec<String> {
    rows.into_iter()
        .map(|row| match row {
            Offer::File(path) | Offer::Folder(path) => path,
            other => panic!("a row that is no path: {}", other.title()),
        })
        .collect()
}

#[test]
fn an_at_with_nothing_after_it_offers_the_files_nearest_to_the_root_as_it_always_did() {
    for seed in 1..=4u64 {
        let list = paths(seed, 2000);
        for most in [0usize, 1, 5, 8, 40, 99_999] {
            assert_eq!(paths_of(files(&list, "", most)), old_nearest(&list, most), "files, seed {seed}, most {most}");
            assert_eq!(paths_of(files(&list, " \t ", most)), old_nearest(&list, most), "words of nothing, seed {seed}, most {most}");
            assert_eq!(paths_of(folders(&list, "", most)), old_nearest(&list, most), "folders, seed {seed}, most {most}");
        }
    }
    // Paths that are alike in how many folders are above them and how long they are stand in the order of their letters, whatever the order of the list.
    let alike: Vec<String> = ["b/bb", "a/zz", "a/aa", "c/cc", "x", "w"].iter().map(|path| path.to_string()).collect();
    assert_eq!(paths_of(files(&alike, "", 4)), ["w", "x", "a/aa", "a/zz"]);
}

#[test]
fn the_folders_of_the_files_are_each_once_shortest_first_as_they_always_were() {
    let mut rng = Rng::new(77);
    for seed in 1..=4u64 {
        let mut list = paths(seed, 1500);
        // Paths that begin with a slash, end with one, hold two in a row, or hold none.
        for odd in ["/lead/file", "trail/", "a//b", "plain", "", "/", "//", "x/y/z/", "ё/й/日本/e\u{301}"] {
            list.insert(rng.below(list.len()), odd.to_string());
        }
        assert_eq!(folders_of(&list), old_folders_of(&list), "seed {seed}");
    }
}

#[test]
fn a_project_of_three_hundred_thousand_files_names_the_one_that_a_word_names_and_lists_the_nearest() {
    let mut list: Vec<String> = Vec::with_capacity(300_100);
    for package in 0..60 {
        for module in 0..50 {
            for file in 0..100 {
                list.push(format!("packages/pkg{package:03}/src/module{module:03}/component_{file:04}.rs"));
            }
        }
    }
    list.extend(["README.md", "Cargo.toml", "docs/the_needle_file.md", "docs/guide/needle_notes.txt"].map(String::from));
    list.sort();
    assert!(list.len() >= 300_000);
    // The word names one file, and it is the first; the count of those that went with it is what the panel and the menu are told.
    let named = paths_of(files(&list, "needle_file", 8));
    assert_eq!(named.first().map(String::as_str), Some("docs/the_needle_file.md"), "{named:?}");
    // Nothing typed offers those nearest: the files at the root first (the shorter name first), then the one with a folder above it, then the one with two.
    let near = paths_of(files(&list, "", 4));
    assert_eq!(near, ["README.md", "Cargo.toml", "docs/the_needle_file.md", "docs/guide/needle_notes.txt"].map(String::from));
    // The folders of all of them are known once each, the shortest first: docs, docs/guide, packages, 60 packages, their 60 source folders and 3000 modules.
    let all = folders_of(&list);
    assert_eq!(all.len(), 2 + 1 + 60 + 60 + 3000);
    assert_eq!(&all[..3], ["docs", "packages", "docs/guide"]);
}
