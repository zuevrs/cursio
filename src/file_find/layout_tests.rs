//! A name typed with the Russian layout on, where the English one was meant (`ыкс` is `src`): the search of files looks for the same keys on the other layout where the words as they were typed
//! find no file, in the Files panel and in the `@` list alike (`find_counted`, `Narrowing`, `find_recent_first_by`, `marks`). What a query finds as typed is what it always found, and the other
//! form is asked only when that is nothing.

use super::*;
use std::sync::Arc;

fn strings(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|path| path.to_string()).collect()
}

/// A project of English names, with one name that is Russian.
fn project() -> Vec<String> {
    strings(&["src/main.rs", "src/workspace.rs", "docs/readme.md", "docs/привет.md", "Cargo.toml"])
}

/// The paths that `find` gives for `query`, as text.
fn found(files: &[String], query: &str) -> Vec<String> {
    find(files, query, 10).into_iter().map(|at| files[at].clone()).collect()
}

#[test]
fn a_name_typed_on_the_russian_layout_finds_what_the_same_keys_on_the_english_one_find() {
    let files = project();
    let src = found(&files, "src");
    assert!(!src.is_empty(), "the keys are a word that this project has");
    assert_eq!(found(&files, "ыкс"), src);
    // A capital is the same keys, and so is a name with its dot (the key of `ю`) and a path with its slash (the key that makes a dot on the Russian layout).
    assert_eq!(found(&files, "ЫКС"), src);
    assert_eq!(found(&files, "ьфштюкы"), found(&files, "main.rs"));
    assert_eq!(found(&files, "ыкс.ьфшт"), found(&files, "src/main"));
    assert_eq!(found(&files, "ыкс.ьфшт"), ["src/main.rs"]);
    assert_eq!(found(&files, "куфвьу"), ["docs/readme.md"]);
}

#[test]
fn what_is_typed_as_it_was_meant_is_what_is_found_and_the_other_layout_adds_nothing() {
    // A name that is itself Russian is found as typed, and English keys that read as Russian name it too where they find nothing as typed.
    let files = project();
    assert_eq!(found(&files, "привет"), ["docs/привет.md"]);
    assert_eq!(found(&files, "ghbdtn"), ["docs/привет.md"]);
    // A name that the words as typed find is the only one that is listed: the keys on the other layout, which would find `src/main.rs`, are not asked.
    let both = strings(&["ыкс/notes.md", "src/main.rs"]);
    assert_eq!(found(&both, "ыкс"), ["ыкс/notes.md"]);
    assert_eq!(found(&both, "src"), ["src/main.rs"]);
    // The count says as much.
    assert_eq!(find_counted(&both, "ыкс", 10), (vec![0], 1));
}

#[test]
fn a_query_that_cannot_be_read_as_the_other_layout_is_found_as_typed_and_nothing_more() {
    let files = project();
    // Letters of both layouts, digits and marks alone, nothing at all.
    for query in ["ыкс main", "123", "[];',.", "", "   "] {
        assert!(found(&files, query).is_empty(), "{query:?}");
    }
    assert_eq!(find_counted(&files, "   ", 10), (Vec::new(), 0));
    // The same keys with Russian letters on the marks that carry them are read, though: `хъжэбю` is `[];',.`, which no path has.
    assert_eq!(find_counted(&files, "хъжэбю", 10), (Vec::new(), 0));
}

/// A project of three thousand paths of which half have a `src` in them, so that `sr` goes with fewer paths than `s` does.
fn long_project() -> Arc<Vec<String>> {
    let mut list: Vec<String> = (0..1500).map(|n| format!("pkg{}/src/mod{}/file{n}.rs", n % 11, n % 7)).collect();
    list.extend((0..1500).map(|n| format!("docs/note{n}.md")));
    list.sort();
    Arc::new(list)
}

#[test]
fn typed_key_by_key_on_the_russian_layout_the_search_that_keeps_the_last_words_finds_what_the_whole_list_does() {
    let list = long_project();
    let mut narrowing = Narrowing::default();
    narrowing.is_for(&list);
    for query in ["ы", "ык", "ыкс", "ык", "ыкс", "ыкс.", "ыкс.ь"] {
        for most in [7usize, 40] {
            assert_eq!(narrowing.find_counted(&list, query, most), find_counted(&list, query, most), "{query:?}, {most}");
        }
    }
    // The other form is a query of its own that is kept like any other: after `ы`, `ык` and `ыкс`, the next key looks at the paths that went with `sr` and not at the whole list.
    let mut narrowing = Narrowing::default();
    narrowing.is_for(&list);
    for query in ["ы", "ык"] {
        narrowing.find_counted(&list, query, 40);
    }
    narrowing.find_counted(&list, "ыкс", 40);
    assert_eq!(narrowing.scored(), find_counted(&list, "sr", 40).1, "the paths that went with `sr` are the ones looked at");
    assert!(narrowing.scored() < list.len());
}

#[test]
fn a_file_that_was_worked_on_is_found_by_the_other_layout_too() {
    let files = strings(&["src/main.rs"]);
    let recent = strings(&["docs/readme.md"]);
    assert_eq!(find_recent_first(&files, &recent, "куфвьу", 5), ["docs/readme.md"], "a recent file that is not in the list");
    assert_eq!(find_recent_first(&files, &recent, "ьфшт", 5), ["src/main.rs"], "a file of the list, with a recent one that does not go with the words");
    assert_eq!(find_recent_first(&files, &recent, "ЬФШТ", 5), ["src/main.rs"]);
    assert!(find_recent_first(&files, &recent, "ячя", 5).is_empty());
}

#[test]
fn the_letters_that_the_other_layout_found_are_the_ones_that_are_marked() {
    let places = marks("src/main.rs", "ыкс");
    assert_eq!(places, [0, 1, 2], "`src` is the folder");
    assert_eq!(places, marks("src/main.rs", "src"));
    // Words as typed are marked where they are, and a query with none of them in the path marks none.
    assert_eq!(marks("docs/привет.md", "прив"), [5, 6, 7, 8]);
    assert!(marks("src/main.rs", "ячя").is_empty());
}
