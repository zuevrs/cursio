//! The names of the files in a folder are whatever is on the disk (Russian, Chinese, an emoji, one name of 600 letters), and what is
//! typed into the search of the Files panel is whatever a person types. Neither may panic the search, and what it marks must be
//! whole letters of the name, in order, at places that are letters of the path.

use super::*;
use crate::testkit::hostile;

/// Every hostile text as the name of a file: alone, in a folder of its own, and as a folder over a plain file. A name is one line.
fn paths() -> Vec<String> {
    let mut out: Vec<String> = vec!["src/main.rs".into(), "README.md".into(), "docs/отчёт.md".into(), "docs/日本語/メモ.txt".into()];
    for (_, text) in hostile::texts() {
        let line = text.replace(['\n', '\r'], " ");
        out.push(format!("src/{line}"));
        out.push(format!("{line}/lib.rs"));
        out.push(line);
    }
    out
}

#[test]
fn every_hostile_query_is_searched_among_every_hostile_name_and_no_panic() {
    let files = paths();
    for (name, query) in hostile::texts() {
        let (found, total) = find_counted(&files, &query, 8);
        assert!(found.len() <= 8 && found.len() <= total, "`{name}`: {} found of {total}", found.len());
        assert!(found.iter().all(|at| *at < files.len()), "`{name}` found a place that is not a file");
        let mut once = found.clone();
        once.sort_unstable();
        once.dedup();
        assert_eq!(once.len(), found.len(), "`{name}` found a file twice");
        if query.split_whitespace().next().is_none() {
            assert_eq!((found.len(), total), (0, 0), "`{name}` has no word and found files");
        }
    }
}

#[test]
fn what_is_marked_is_letters_of_the_path_and_each_stretch_of_it_is_whole_letters() {
    for path in paths() {
        let cut = path.rfind('/').map_or(0, |at| at + 1);
        let (folders, file) = path.split_at(cut);
        let first = folders.chars().count();
        let letters = path.chars().count();
        for (name, query) in hostile::texts().into_iter().filter(|(_, text)| text.len() <= 160) {
            let marked = marks(&path, &query);
            assert!(marked.iter().all(|at| *at < letters), "`{name}` marked a place past the end of {path:?}");
            assert!(marked.windows(2).all(|pair| pair[0] < pair[1]), "`{name}`: the places are not in order, once each: {marked:?}");
            for (part, from) in [(folders, 0), (file, first)] {
                let ranges = marked_ranges(part, from, &marked);
                for range in &ranges {
                    assert!(range.start < range.end, "`{name}`: an empty stretch {range:?} of {part:?}");
                    assert!(part.is_char_boundary(range.start) && part.is_char_boundary(range.end), "`{name}`: {range:?} cuts a letter of {part:?}");
                }
                assert!(ranges.windows(2).all(|pair| pair[0].end < pair[1].start), "`{name}`: stretches that touch are not one: {ranges:?}");
            }
        }
    }
}

#[test]
fn a_name_in_russian_is_found_by_its_letters_in_any_case_and_marked_whole() {
    let files: Vec<String> = ["src/main.rs", "docs/отчёт.md", "docs/otchet.md"].map(String::from).to_vec();
    assert_eq!(find(&files, "ОТЧ", 5), vec![1]);
    assert_eq!(find(&files, "otchet", 5), vec![2]);
    assert_eq!(find(&files, "отчёт md", 5), vec![1]);
    let marked = marks(&files[1], "ОТЧ");
    assert_eq!(marked, vec![5, 6, 7]);
    assert_eq!(marked_ranges("отчёт.md", 5, &marked), vec![0..6]);
    assert!(marked_ranges("docs/", 0, &marked).is_empty());
}
