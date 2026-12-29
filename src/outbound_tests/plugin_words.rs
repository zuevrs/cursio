//! What the words of Cursio say about plugins that a person reads before turning one on (fix108, the questions that `fix103` left:
//! `L3` here). A screen or a help that says what an agent cannot do must say what is true, and what is true is this: Cursio's own commands
//! keep an agent from turning a plugin on (`cursio plugin enable` refuses in an agent pane and asks for a terminal; the window asks its own
//! card), while an agent runs as the person and can reach the files and the socket that Cursio reaches. The words are read as text, as the
//! other pins of this audit read the workflows: a line of them that moves is a new fact for the owner to look at, not a quiet edit.


/// The text of a place: a file, or for a folder the files of it in the order of their names, read as one text.
fn read(rel: &str) -> String {
    let path = crate::testkit::tree::root().join(rel);
    let text = if path.is_dir() {
        let mut files: Vec<_> = std::fs::read_dir(&path).unwrap_or_else(|why| panic!("{rel} was not read: {why}")).map(|entry| entry.expect("an entry of the folder").path()).collect();
        files.sort();
        files.iter().map(|file| std::fs::read_to_string(file).unwrap_or_else(|why| panic!("{} was not read: {why}", file.display()))).collect::<Vec<_>>().join("\n")
    } else {
        std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("{rel} was not read: {why}"))
    };
    text.replace('\u{2019}', "'")
}

/// Where the sentence stood: the page of Settings and its card, the help of `cursio plugin`, the guide that agents read, the two
/// other texts that agents read (the help of the `cursio` tool in `control.rs` and the built-in skill in `library.rs`) and `SECURITY.md`.
/// Mended to the new fact (b2606): the guide is put together from the parts in `src/plugin_scaffold_guide/` (one for each language and the parts they share), no longer written
/// inside `plugin_scaffold.rs`, so its place is that folder, with every part read as the one text that the guide is.
const PLACES: &[&str] =
    &["src/settings_ui/plugins_page.rs", "core/src/plugin_cmd.rs", "src/plugin_scaffold_guide", "core/src/control.rs", "core/src/library.rs", "SECURITY.md"];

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

/// The record of where a plugin came from is the other guard of the same kind (`fix120`, d1): `cursio plugin build`, `dev` and `install --build`
/// refuse in an agent pane for a plugin that has a `source.json` (`plugin_cmd::build_refused_from_pane`), and an agent that runs as the person can
/// delete the file and then build. `SECURITY.md` says so in the words it uses for the guard of turning a plugin on.
#[test]
fn security_md_says_that_the_record_of_a_plugins_source_is_a_guard_and_not_a_wall_too() {
    let text = read("SECURITY.md");
    assert!(text.contains("`source.json`") && text.contains("it can delete `source.json` and then build"), "SECURITY.md must say that the agent can delete the record");
    let after = &text[text.find("it can delete `source.json`").unwrap()..];
    assert!(after.contains("that too is a guard and not a wall"), "and that this is a guard and not a wall");
    assert!(text.contains("refuse in an agent pane for a plugin that has it"), "and what the record does: the build commands refuse for a plugin that has one");
}
