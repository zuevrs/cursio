//! The one command that puts the list of the vertical tabs at the other edge (`tabs_side`, build187, b673): `Put the tab list on the right` while it
//! stands at the left, `Put the tab list on the left` while it stands at the right. It says the state it goes to, has no key of its own, and the words a
//! person types find it.
use super::*;

#[test]
fn the_command_says_the_side_it_goes_to_in_each_state_and_is_in_the_list() {
    assert_eq!(Command::TabsSide.title(), "Put the tab list on the right");
    assert_eq!(Command::TabsSide.title_while_on(), Some("Put the tab list on the left"));
    assert!(Command::ALL.contains(&Command::TabsSide), "it is in the list of commands, once");
    assert_eq!(Command::ALL.iter().filter(|command| **command == Command::TabsSide).count(), 1);
    assert!(!Command::TabsSide.title().starts_with("Toggle"));
    assert_eq!(Command::TabsSide.shortcut(), None, "a command of the palette alone has no key");
    assert!(!Command::TabsSide.opens_a_list(), "it does its work when it is chosen");
}

/// What the ranker puts first for a query, among every command.
fn first(query: &str) -> Option<Choice> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).first().map(|hit| entries[hit.entry].choice.clone())
}

/// The row of the command as the window lists it: `Entry::command` is the row while the list stands at the left, and while it stands at the right the window gives the row the
/// title of the other edge (`while_on` of `workspace/palette.rs`). A sentence of words is matched against that title, letters in order, so a person finds the row by the words
/// of what it does NOW; the word of one edge alone (`left`, `right`) is among the keywords and finds it in either state.
fn entry_with_the_list_at(right: bool) -> Entry {
    let entry = Entry::command(Command::TabsSide);
    match Command::TabsSide.title_while_on() {
        Some(title) if right => Entry { title: title.to_string(), ..entry },
        _ => entry,
    }
}

#[test]
fn the_words_a_person_types_find_it_in_both_states() {
    for (right, queries) in [
        (false, ["put the tab list on the right", "put tab list right", "mirror", "right", "left"]),
        (true, ["put the tab list on the left", "put tab list left", "mirror", "right", "left"]),
    ] {
        let entries = vec![entry_with_the_list_at(right)];
        for query in queries {
            assert_eq!(rank(&entries, query).len(), 1, "{query:?} finds it while the list stands at the {}", if right { "right" } else { "left" });
        }
    }
    // Among every command the words of its title put it first.
    assert_eq!(first("put the tab list on the right"), Some(Choice::Command(Command::TabsSide)));
    // The two commands that put the list away are not taken for it: they say `hide` and `show`, not `put ... on`.
    assert_ne!(first("hide the tab list"), Some(Choice::Command(Command::TabsSide)));
}

#[test]
fn the_keywords_name_the_list_and_the_two_edges() {
    let words: Vec<&str> = Command::TabsSide.keywords().split(' ').collect();
    for word in ["tab", "tabs", "list", "sidebar", "side", "right", "left", "vertical", "mirror", "edge"] {
        assert!(words.contains(&word), "it is found by {word}: {:?}", Command::TabsSide.keywords());
    }
}

#[test]
fn it_sets_no_switch_of_a_page_and_its_titles_are_not_those_of_another_command() {
    assert!(!Command::TabsSide.is_setting(), "`set ` lists the switches of the pages; this one is a command of the palette that the choice of Settings also writes");
    for other in Command::ALL.iter().filter(|command| **command != Command::TabsSide) {
        assert_ne!(other.title(), Command::TabsSide.title());
        assert_ne!(other.title_while_on(), Command::TabsSide.title_while_on());
    }
}
