//! The letters drawn in the accent for a row that the same keys on the other layout found (`fuzzy::other_layout`, `title_marks`, `path_marks`): the places that the English query would mark,
//! and the typed form's own where it is in the title.
use super::*;

#[test]
fn a_title_that_the_other_layout_found_is_marked_where_the_english_query_marks_it() {
    let marks = title_marks("src", "src/main");
    assert!(!marks.is_empty(), "the English query marks something");
    assert_eq!(title_marks("ыкс", "src/main"), marks);
}

#[test]
fn what_the_typed_form_finds_in_the_title_is_marked_as_typed() {
    let marks = title_marks("при", "Привет");
    assert_eq!(marks, vec![0, 1, 2]);
}

#[test]
fn a_path_that_the_other_layout_found_is_marked_in_its_name_and_its_folders_as_the_english_query_marks_it() {
    let (in_name, in_dir) = path_marks("src", "src/card.rs", false);
    assert!(!in_name.is_empty() || !in_dir.is_empty(), "the English query marks something");
    assert_eq!(path_marks("ыкс", "src/card.rs", false), (in_name, in_dir));
    assert_eq!(path_marks("ыкс", "src/card.rs", true), path_marks("src", "src/card.rs", true));
}

#[test]
fn a_query_that_is_in_neither_form_marks_nothing_more_than_it_did() {
    assert_eq!(title_marks("яяя", "src/main"), title_marks("zzz", "src/main"));
    assert!(title_marks("яяя", "src/main").is_empty());
}
