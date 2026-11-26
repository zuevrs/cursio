//! What the words of SECURITY.md say about a plugin of kind `luau`: code that runs inside the window and starts no program, as against a plugin that is a program and runs with the person's
//! account. The words are read as text, as the other pins of this audit read them, and the numbers in them are the engine's own, so that a limit that moves is a sentence to mend and not a
//! quiet edit.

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

#[cfg(feature = "luau")]
#[test]
fn security_md_gives_the_sandbox_the_deadlines_the_memory_and_the_breaker_that_the_engine_holds_a_luau_plugin_to() {
    let (limits, budgets) = (crate::luau_host::Limits::default(), crate::plugin_host::Budgets::default());
    let text = flat(&read("SECURITY.md"));
    let deadlines = format!("a call that runs past {} seconds (the load, past {})", limits.call.as_secs(), limits.load.as_secs());
    assert!(text.contains(&deadlines), "SECURITY.md does not give the deadlines of the engine: {deadlines}");
    let memory = format!("a script that grows past {} mib is stopped", limits.memory >> 20);
    assert!(text.contains(&memory), "SECURITY.md does not give the memory cap of the engine: {memory}");
    assert_eq!(budgets.max_failures, 3, "the breaker's count moved: SECURITY.md says three times");
    assert_eq!(budgets.failure_window.as_secs(), 60, "the breaker's window moved: SECURITY.md says within a minute");
    assert!(
        text.contains("three times within a minute stays down until you turn it off and on"),
        "SECURITY.md does not say that the breaker keeps a plugin down until it is turned off and on"
    );
    assert!(
        text.contains("they cannot open a file, a connection or a program, and `require` takes only the `.luau` files of their own folder"),
        "SECURITY.md does not say what the sandbox leaves out"
    );
    assert!(
        text.contains("through the calls that any plugin makes, under the same permissions"),
        "SECURITY.md does not say that a Luau plugin reaches the window through the same door as a program"
    );
}
