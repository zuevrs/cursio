//! The one command that puts the strip of the horizontal tabs at the other edge (`strip_at`, his A1039f): `Put the tabs at the bottom` while the strip stands along the top, `Put the tabs at the top`
//! while it stands at the bottom. It says the state it goes to, has no key of its own, and the words a person types find it; it is not the command that puts the LIST at the other edge (`tabs_side_tests.rs`).
use super::*;

#[test]
fn the_command_says_the_edge_it_goes_to_in_each_state_and_is_in_the_list_once() {
    assert_eq!(Command::TabsStripAt.title(), "Put the tabs at the bottom");
    assert_eq!(Command::TabsStripAt.title_while_on(), Some("Put the tabs at the top"));
    assert_eq!(Command::ALL.iter().filter(|command| **command == Command::TabsStripAt).count(), 1, "it is in the list of commands, once");
    assert!(!Command::TabsStripAt.title().starts_with("Toggle"));
    assert_eq!(Command::TabsStripAt.shortcut(), None, "a command of the palette alone has no key");
    assert!(!Command::TabsStripAt.opens_a_list(), "it does its work when it is chosen");
    assert!(!Command::TabsStripAt.is_setting(), "`set ` lists the switches of the pages; this one is a command of the palette that the choice of Settings also writes");
}

/// What the ranker puts first for a query, among every command.
fn first(query: &str) -> Option<Choice> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).first().map(|hit| entries[hit.entry].choice.clone())
}

/// The row of the command as the window lists it: `Entry::command` is the row while the strip stands along the top, and while it stands at the bottom the window gives the row the title of the other
/// edge (`while_on` of `workspace/palette.rs`). A sentence of words is matched against that title, so a person finds the row by the words of what it does NOW; the word of one edge alone is among the
/// keywords and finds it in either state.
fn entry_with_the_strip_at(bottom: bool) -> Entry {
    let entry = Entry::command(Command::TabsStripAt);
    match Command::TabsStripAt.title_while_on() {
        Some(title) if bottom => Entry { title: title.to_string(), ..entry },
        _ => entry,
    }
}

#[test]
fn the_words_a_person_types_find_it_in_both_states() {
    for (bottom, queries) in [
        (false, ["put the tabs at the bottom", "put tabs bottom", "tabs bottom", "bottom", "top"]),
        (true, ["put the tabs at the top", "put tabs top", "tabs top", "bottom", "top"]),
    ] {
        let entries = vec![entry_with_the_strip_at(bottom)];
        for query in queries {
            assert_eq!(rank(&entries, query).len(), 1, "{query:?} finds it while the strip stands at the {}", if bottom { "bottom" } else { "top" });
        }
    }
    // Among every command the words of its title put it first.
    assert_eq!(first("put the tabs at the bottom"), Some(Choice::Command(Command::TabsStripAt)));
    // The command of the list's edge is not taken for it, and it is not taken for that one.
    assert_ne!(first("put the tab list on the right"), Some(Choice::Command(Command::TabsStripAt)));
    assert_ne!(first("hide the tab list"), Some(Choice::Command(Command::TabsStripAt)));
}

#[test]
fn the_keywords_name_the_strip_and_the_two_edges() {
    let words: Vec<&str> = Command::TabsStripAt.keywords().split(' ').collect();
    for word in ["tab", "tabs", "strip", "bar", "horizontal", "top", "bottom", "foot", "edge", "window"] {
        assert!(words.contains(&word), "it is found by {word}: {:?}", Command::TabsStripAt.keywords());
    }
}

#[test]
fn its_titles_are_not_those_of_another_command() {
    for other in Command::ALL.iter().filter(|command| **command != Command::TabsStripAt) {
        assert_ne!(other.title(), Command::TabsStripAt.title());
        assert_ne!(other.title_while_on(), Command::TabsStripAt.title_while_on());
    }
}
