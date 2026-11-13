//! The command that says what the window's top buttons do while the list of the vertical tabs is put away (`chrome_when_list_away`, design40): one command that goes to the other
//! state and says the state it goes to, with no key and no list, found by the words a person has for the buttons, the pointer and the list.
use super::*;

#[test]
fn the_command_says_the_state_it_goes_to_and_is_in_the_list() {
    let command = Command::ChromeOnHover;
    assert!(Command::ALL.contains(&command), "{command:?} is in the list of commands");
    assert_eq!(command.title(), "Show the top buttons only on hover while the tab list is away");
    assert_eq!(command.title_while_on(), Some("Always show the top buttons while the tab list is away"), "it is a switch: while it is on, the title is the state it goes to");
    assert!(!command.title().starts_with("Toggle"), "{command:?} says the state, not the word Toggle");
    assert_eq!(command.shortcut(), None, "{command:?} has no key of its own");
    assert!(!command.opens_a_list(), "{command:?} does its work when it is chosen");
}

/// What the ranker puts first for a query, among every command.
fn first(query: &str) -> Option<Choice> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).first().map(|hit| entries[hit.entry].choice.clone())
}

#[test]
fn the_words_a_person_types_find_it() {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    // Words of the title are followed as the title reads; a word of the keywords is found by itself (a query of several words has to sit in the title: `loose`).
    for query in ["top buttons on hover", "show the top buttons only on hover", "buttons only on hover", "traffic", "lights", "chrome", "pill", "pointer"] {
        let found: Vec<Choice> = rank(&entries, query).iter().map(|hit| entries[hit.entry].choice.clone()).collect();
        assert!(found.contains(&Choice::Command(Command::ChromeOnHover)), "{query} finds it");
    }
    assert_eq!(first("show the top buttons only on hover"), Some(Choice::Command(Command::ChromeOnHover)), "its own title finds it first");
    assert_ne!(first("hide the tab list"), Some(Choice::Command(Command::ChromeOnHover)), "and the pair that puts the list away is not taken for it");
}

#[test]
fn the_keywords_name_the_buttons_the_pointer_and_the_list() {
    let words: Vec<&str> = Command::ChromeOnHover.keywords().split(' ').collect();
    for word in ["buttons", "hover", "pointer", "lights", "away", "list", "tabs", "sidebar", "vertical", "chrome"] {
        assert!(words.contains(&word), "ChromeOnHover is found by {word}: {:?}", Command::ChromeOnHover.keywords());
    }
}
