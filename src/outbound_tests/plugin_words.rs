//! What the words of Cursio say about plugins that a person reads before turning one on (fix108, the questions that `fix103` left:
//! `L3` here). A screen or a help that says what an agent cannot do must say what is true, and what is true is this: Cursio's own commands
//! keep an agent from turning a plugin on (`cursio plugin enable` refuses in an agent pane and asks for a terminal; the window asks its own
//! card), while an agent runs as the person and can reach the files and the socket that Cursio reaches. The words are read as text, as the
//! other pins of this audit read the workflows: a line of them that moves is a new fact for the owner to look at, not a quiet edit.

use std::path::Path;

fn read(rel: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)).unwrap_or_else(|why| panic!("{rel} was not read: {why}")).replace('\u{2019}', "'")
}

/// Where the sentence stood: the page of Settings and its card, the help of `cursio plugin`, the guide that agents read, the two
/// other texts that agents read (the help of the `cursio` tool in `control.rs` and the built-in skill in `library.rs`) and `SECURITY.md`.
const PLACES: &[&str] =
    &["src/settings_ui/plugins_page.rs", "src/plugin_cmd.rs", "src/plugin_scaffold.rs", "src/control.rs", "src/library.rs", "SECURITY.md"];

/// The old words, each as it stood: they say that an agent cannot, as if nothing but a person could.
const OLD: &[&str] = &[
    "an agent can write one, but not enable it",
    "an agent can write a plugin, but not enable it",
    "Only you can turn a plugin on",
    "Only a person can turn a plugin on",
    "only a person in a terminal outside an agent pane",
    "**Only a person** can enable or approve a plugin",
    "and only a person turns one on",
    "Only a person outside an agent pane can turn a plugin on",
    "you cannot and must not run `cursio plugin enable`",
];

#[test]
fn what_says_that_an_agent_cannot_turn_a_plugin_on_says_that_it_is_cursios_own_commands_that_keep_it() {
    for place in PLACES {
        let text = read(place);
        for old in OLD {
            assert!(!text.contains(old), "{place} still says {old:?}: an agent runs as the person, so what keeps it from turning a plugin on is Cursio's own commands");
        }
        assert!(text.contains("own commands keep"), "{place} does not say that Cursio's own commands are what keep an agent from turning a plugin on");
    }
}

#[test]
fn the_words_of_security_md_say_what_that_guard_is_and_what_it_is_not() {
    let text = read("SECURITY.md");
    assert!(text.contains("Cursio's own commands keep an agent from turning one on"), "the sentence of the question, as it was put");
    assert!(text.contains("a guard and not a wall"), "an agent runs as you: the commands are a guard, not a wall");
}
