//! What the words of SECURITY.md say about a plugin of kind `luau`: code that runs inside the window and starts no program, as against a plugin that is a program and runs with the person's
//! account. The words are read as text, as the other pins of this audit read them.

use std::path::Path;

fn read(rel: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)).unwrap_or_else(|why| panic!("{rel} was not read: {why}"))
}

/// A text as one line of single spaces, in lower case: what a paragraph says does not depend on where its lines break.
fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

#[test]
fn security_md_says_that_a_plugin_of_kind_luau_is_no_program_and_what_its_approval_pins() {
    let text = flat(&read("SECURITY.md"));
    assert!(
        !text.contains("a plugin is a program that runs with your account's access."),
        "SECURITY.md calls every plugin a program: a plugin of kind `luau` is code that runs in the window and starts none"
    );
    assert!(text.contains("a program that runs with your account's access, unless its kind is `luau`"), "the first sentence says which plugin is a program");
    assert!(text.contains("a plugin of kind `luau` has no `run` line and starts no program"), "SECURITY.md does not say that a Luau plugin starts no program");
    assert!(text.contains("approval keeps the hash of every `.luau` file of its folder, at any depth"), "SECURITY.md does not say what the approval of a Luau plugin pins");
    assert!(text.contains("`needs approval` as a changed `plugin.toml` does"), "SECURITY.md does not say that a changed Luau file asks for the approval again");
}
