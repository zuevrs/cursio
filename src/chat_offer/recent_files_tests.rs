//! The files that a Thread worked on last stand first in what an `@` offers, and what is offered without them is what it was.

use super::*;

fn strings(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|path| path.to_string()).collect()
}

fn paths(offers: Vec<Offer>) -> Vec<String> {
    offers
        .into_iter()
        .filter_map(|offer| match offer {
            Offer::File(path) => Some(path),
            _ => None,
        })
        .collect()
}

#[test]
fn nothing_typed_offers_the_files_the_thread_worked_on_and_then_those_nearest_to_the_root() {
    let index = strings(&["Cargo.toml", "README.md", "src/main.rs", "src/lib.rs", "src/deep/er/x.rs"]);
    let recent = strings(&["src/lib.rs", "src/deep/er/x.rs"]);
    assert_eq!(paths(files_with_recent(&index, &recent, "", 4)), ["src/lib.rs", "src/deep/er/x.rs", "README.md", "Cargo.toml"]);
    // A recent file that is also among the nearest is offered once.
    assert_eq!(paths(files_with_recent(&index, &strings(&["README.md"]), "  ", 3)), ["README.md", "Cargo.toml", "src/lib.rs"]);
    // Where there are more recent files than rows, the latest are the rows.
    assert_eq!(paths(files_with_recent(&index, &recent, "", 1)), ["src/lib.rs"]);
}

#[test]
fn with_none_worked_on_the_files_are_what_they_were() {
    let index = strings(&["a/lib.rs", "b/lib.rs", "c/lib.rs", "Cargo.toml"]);
    for typed in ["", "lib", "c", "zzz"] {
        assert_eq!(paths(files_with_recent(&index, &[], typed, 5)), paths(files(&index, typed, 5)), "typed {typed:?}");
    }
}

#[test]
fn the_list_of_an_at_puts_a_recent_file_before_the_others_that_go_as_well() {
    let index = strings(&["a/lib.rs", "b/lib.rs", "c/lib.rs"]);
    let recent = strings(&["c/lib.rs"]);
    let with = Sources { files: &index, recent: &recent, ..Sources::default() };
    assert_eq!(paths(mentions(&with, "lib", 8)), ["c/lib.rs", "a/lib.rs", "b/lib.rs"]);
    let without = Sources { files: &index, ..Sources::default() };
    assert_eq!(paths(mentions(&without, "lib", 8)), ["a/lib.rs", "b/lib.rs", "c/lib.rs"]);
}
