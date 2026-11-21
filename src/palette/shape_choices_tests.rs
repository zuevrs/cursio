//! The two commands that came with the choices of the shape of the window (his A1046b and A1046c): `Reveal the tabs`, which brings the tabs that Settings says are `Hidden`, and the switch `Show only online
//! computers` / `Show every computer`, which writes the same key as the switch `Only online` of the Computers page. Each says what it does, neither has a key of its own (the tabs that are hidden come
//! back by F6 and by the View menu as well, `workspace/tabs_hidden_tests.rs`), and the words a person types find them.
use super::*;

#[test]
fn reveal_the_tabs_says_what_it_does_is_in_the_list_once_and_has_no_key_of_its_own() {
    assert_eq!(Command::RevealTabs.title(), "Reveal the tabs");
    assert_eq!(Command::RevealTabs.title_while_on(), None, "it is a press, and not a switch with two titles");
    assert_eq!(Command::ALL.iter().filter(|command| **command == Command::RevealTabs).count(), 1, "it is in the list of commands, once");
    assert!(!Command::RevealTabs.title().starts_with("Toggle"));
    assert_eq!(Command::RevealTabs.shortcut(), None, "a command of the palette alone has no key");
    assert!(!Command::RevealTabs.opens_a_list(), "it does its work when it is chosen");
}

#[test]
fn the_switch_says_the_state_it_goes_to_in_each_state_is_in_the_list_once_and_has_no_key_of_its_own() {
    assert_eq!(Command::ToggleOnlyOnline.title(), "Show only online computers");
    assert_eq!(Command::ToggleOnlyOnline.title_while_on(), Some("Show every computer"));
    assert_eq!(Command::ALL.iter().filter(|command| **command == Command::ToggleOnlyOnline).count(), 1, "it is in the list of commands, once");
    assert!(!Command::ToggleOnlyOnline.title().starts_with("Toggle"));
    assert_eq!(Command::ToggleOnlyOnline.shortcut(), None, "a command of the palette alone has no key");
    assert!(!Command::ToggleOnlyOnline.opens_a_list(), "it does its work when it is chosen");
}

/// What the ranker puts first for a query, among every command.
fn first(query: &str) -> Option<Choice> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).first().map(|hit| entries[hit.entry].choice.clone())
}

#[test]
fn the_words_a_person_types_find_each_command_first() {
    assert_eq!(first("reveal the tabs"), Some(Choice::Command(Command::RevealTabs)));
    assert_eq!(first("show only online computers"), Some(Choice::Command(Command::ToggleOnlyOnline)));
    // The older commands of the tabs keep their own words: the new one does not take them.
    assert_eq!(first("hide the tab list"), Some(Choice::Command(Command::HideTabList)));
    assert_eq!(first("show the tab list"), Some(Choice::Command(Command::ShowTabList)));
}

#[test]
fn the_keywords_name_what_each_does() {
    for (command, words) in [
        (Command::RevealTabs, ["reveal", "tabs", "list", "strip", "hidden", "bring", "back", "drawer"]),
        (Command::ToggleOnlyOnline, ["only", "online", "computers", "ssh", "connected", "offline", "hide", "list"]),
    ] {
        let found: Vec<&str> = command.keywords().split(' ').collect();
        for word in words {
            assert!(found.contains(&word), "{command:?} is found by {word}: {:?}", command.keywords());
        }
    }
}

#[test]
fn their_titles_are_not_those_of_another_command() {
    for command in [Command::RevealTabs, Command::ToggleOnlyOnline] {
        for other in Command::ALL.iter().filter(|other| **other != command) {
            assert_ne!(other.title(), command.title(), "{other:?} and {command:?}");
            if command.title_while_on().is_some() {
                assert_ne!(other.title_while_on(), command.title_while_on(), "{other:?} and {command:?}");
                assert_ne!(Some(other.title()), command.title_while_on(), "{other:?} and {command:?}");
            }
        }
    }
}
