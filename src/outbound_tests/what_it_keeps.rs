//! What the words of Cursio say about the copies of a person's files that it keeps (fix108 `o6`, L7 of fix103). A checkpoint of a folder that
//! is not in git goes to a store of its own in Cursio's data folder and takes everything but the heavy and generated paths, so a `.env` or a
//! key that is there is copied too and stays for as many turns as the store keeps. Nothing is built for it: the words say what is true, so
//! that nobody learns it from a backup of the data folder. They are read as text, as the other pins of this audit read the files.

use std::path::Path;

fn read(rel: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)).unwrap_or_else(|why| panic!("{rel} was not read: {why}"))
}

/// A text as one line of single spaces, in lower case: what a paragraph says does not depend on where its lines break.
fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

#[test]
fn security_md_and_the_readme_say_that_a_folder_with_no_git_has_its_files_copied_secrets_included_and_for_how_long() {
    for place in ["SECURITY.md", "README.md"] {
        let text = flat(&read(place));
        assert!(text.contains("in a folder with no git"), "{place} does not say which folders have their files copied");
        assert!(text.contains("secrets included") && text.contains("`.env`"), "{place} does not say that secrets are copied, a `.env` among them");
        assert!(text.contains("undo all can put a `.env` back"), "{place} does not say why they are copied");
        assert!(text.contains("as many turns as the store keeps"), "{place} does not say how long a copy stays");
    }
}

/// The words say that a `.env` is copied. They stop being true the day the shadow store leaves out the names of secrets (the other way
/// of the question, which changes what Undo does for those files): this fails then, and the words are mended with that change.
#[test]
fn the_shadow_store_still_copies_the_files_that_are_named_as_secrets_so_the_words_are_true() {
    let code = read("src/checkpoint.rs");
    let exclude = code
        .split("const SHADOW_EXCLUDE: &str = \"\\")
        .nth(1)
        .and_then(|rest| rest.split("\";").next())
        .expect("the list of what a shadow store leaves out was not found");
    for secret in [".env", ".pem", ".key", "id_", "id_ed25519", "credentials"] {
        assert!(!exclude.contains(secret), "the shadow store leaves out `{secret}` now: SECURITY.md and the README say that it copies secrets, and must be mended with this change");
    }
}
