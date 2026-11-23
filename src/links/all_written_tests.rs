//! Every path that a line writes (`paths::all_written`, b3544): the runs that look like a path and the quoted ones with a space in them, in the order they stand, each once; an
//! address is none, and a line with a run that is far too long is read in one pass and has none.

use super::paths::{self, Written};

fn chars(text: &str) -> Vec<char> {
    text.chars().collect()
}

fn paths_of(text: &str) -> Vec<String> {
    paths::all_written(&chars(text)).into_iter().map(|written| written.path).collect()
}

#[test]
fn the_paths_of_a_line_come_in_the_order_they_stand() {
    assert_eq!(paths_of("see src/main.rs:12 and ./a/b.rs, then (crates/x/lib.rs:7:9)."), ["src/main.rs", "./a/b.rs", "crates/x/lib.rs"]);
    assert_eq!(paths_of("a.rs, b.rs"), ["a.rs", "b.rs"], "a comma ends a path");
    assert_eq!(paths_of("Makefile:9: *** missing separator"), ["Makefile"]);
}

#[test]
fn a_word_and_an_address_are_no_path() {
    assert!(paths_of("the quick brown fox jumps over the lazy dog").is_empty());
    assert!(paths_of("see https://example.com/pic.png and mailto:me@example.com").is_empty());
    assert!(paths_of("std::vec::Vec and ::name").is_empty());
    assert!(paths_of("").is_empty() && paths_of("   ").is_empty());
}

#[test]
fn a_quoted_path_with_a_space_is_one_path_and_the_words_in_it_are_read_too() {
    let found = paths::all_written(&chars("open \"My Notes/idea.txt\" now"));
    assert!(found.iter().any(|written| written.path == "My Notes/idea.txt"), "{found:?}");
    assert!(found.windows(2).all(|pair| pair[0].range.start < pair[1].range.start), "in the order they stand: {found:?}");
}

#[test]
fn a_path_that_stands_twice_is_two_places_and_a_colon_that_begins_a_run_is_not_the_paths() {
    assert_eq!(paths_of("a/b.rs a/b.rs"), ["a/b.rs", "a/b.rs"], "the same path twice in a line is two places on the screen; the caller makes them one file");
    let found = paths::all_written(&chars("::src/lib.rs:3"));
    assert_eq!(found, [Written { range: 2..14, path: "src/lib.rs".to_string(), line: Some(3), column: None }]);
}

#[test]
fn a_run_that_is_far_too_long_has_no_path_and_is_read_at_once() {
    let long = "a".repeat(paths::LONGEST * 40);
    assert!(paths::all_written(&chars(&long)).is_empty());
    let with_path = format!("{long} src/main.rs {long}");
    assert_eq!(paths_of(&with_path), ["src/main.rs"]);
}
