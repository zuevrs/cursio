//! What the object of a tool's row is, as the owner's "why is the text crooked in the rows" (2026-10-21, `fix18_row_look`) asked for it: a path
//! is set as a path (a quiet folder, a name in the medium weight, a link to the file) and nothing else is; a sentence, a command or a name is ONE
//! run in ONE style and is never cut at its first space into a bold word and a smaller rest. What a window draws of it is
//! `window_tests/row_look.rs`.

use super::*;

fn path(path: &str, note: &str) -> rich::Object {
    rich::Object::Path { path: path.into(), note: note.into() }
}

fn words(text: &str) -> rich::Object {
    rich::Object::Words(text.into())
}

#[test]
fn a_sentence_a_name_and_a_device_are_words_in_one_run_and_never_a_bold_word_and_a_small_rest() {
    for said in [
        "Starting first omp agent",
        "agent_start docs",
        "Reading opencode's latest full answer",
        "the docs of xd://agent_start",
        "write xd://agent_start to start the helper",
        "xd://agent_start",
        "Check git status",
        "Waiting for 3 helpers.",
        "version 1.2.3 is out",
    ] {
        assert_eq!(rich::object_of(said, None), words(said), "{said:?} is words, in one run");
    }
}

#[test]
fn a_first_word_that_is_a_path_is_the_path_and_the_rest_is_said_quietly_after_it() {
    for (said, wanted) in [
        ("src/main.rs", path("src/main.rs", "")),
        ("src/main.rs (lines 1-40)", path("src/main.rs", "(lines 1-40)")),
        ("/Users/me/project/README.md (1 - 40)", path("/Users/me/project/README.md", "(1 - 40)")),
        ("Cargo.toml", path("Cargo.toml", "")),
        ("Cargo.toml the manifest", path("Cargo.toml", "the manifest")),
        ("main.rs:42 the entry", path("main.rs:42", "the entry")),
        ("`src/lib.rs`", path("`src/lib.rs`", "")),
        (".gitignore and more", path(".gitignore", "and more")),
        // A title of one word that is no address is the name of a file too (`Makefile`): one run either way, and the link is kept.
        ("Makefile", path("Makefile", "")),
    ] {
        assert_eq!(rich::object_of(said, None), wanted, "{said:?} is a path");
    }
}

#[test]
fn the_file_that_a_call_touches_is_the_path_of_a_sentence_and_the_whole_sentence_is_kept() {
    // The sentence is not cut at its first word: the old row put `Starting` in the place of the file and dropped it from the words.
    assert_eq!(rich::object_of("Starting first omp agent", Some("src/lib.rs")), path("src/lib.rs", "Starting first omp agent"));
    // A word that is only the call's own name (`Edit`) is no sentence, and the verb says it already.
    assert_eq!(rich::object_of("Edit", Some("src/lib.rs")), path("src/lib.rs", ""));
    // A title that names the file without its folder gets the more exact place that the call knows; one that has a folder keeps its own.
    assert_eq!(rich::object_of("Cargo.toml", Some("/w/Cargo.toml")), path("/w/Cargo.toml", ""));
    assert_eq!(rich::object_of("src/a.rs (3 lines)", Some("/w/src/a.rs")), path("src/a.rs", "(3 lines)"));
    // A call that touches nothing has no file to put in its place.
    assert_eq!(rich::object_of("Starting first omp agent", None), words("Starting first omp agent"));
    assert_eq!(rich::object_of("", None), words(""));
}
