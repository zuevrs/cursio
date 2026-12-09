//! The commands for the window's top row (`chrome`): three that set the way (`Show the toolbar on hover`, `Always show the toolbar`, `Hide the toolbar`) and `Reveal toolbar`, which brings a row that
//! is hidden for a moment. None has a key or a list, and each is found by the words a person has for the buttons, the pointer and the row.
use super::*;

const TOOLBAR: [(Command, &str); 4] = [
    (Command::ToolbarOnHover, "Show the toolbar on hover"),
    (Command::ToolbarAlways, "Always show the toolbar"),
    (Command::ToolbarHidden, "Hide the toolbar"),
    (Command::RevealToolbar, "Reveal toolbar"),
];

#[test]
fn each_command_says_the_state_it_goes_to_and_is_in_the_list() {
    for (command, title) in TOOLBAR {
        assert!(Command::ALL.contains(&command), "{command:?} is in the list of commands");
        assert_eq!(command.title(), title);
        assert!(!command.title().starts_with("Toggle"), "{command:?} says the state, not the word Toggle");
        assert_eq!(command.title_while_on(), None, "{command:?} is a command of its own and not a switch");
        assert_eq!(command.shortcut(), None, "{command:?} has no key of its own");
        assert!(!command.opens_a_list(), "{command:?} does its work when it is chosen");
    }
}

/// What the ranker puts first for a query, among every command.
fn first(query: &str) -> Option<Choice> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).first().map(|hit| entries[hit.entry].choice.clone())
}

#[test]
fn the_words_a_person_types_find_them() {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    for (command, title) in TOOLBAR {
        assert_eq!(first(title), Some(Choice::Command(command)), "its own title finds {command:?} first");
        for query in ["toolbar", "traffic", "lights", "chrome"] {
            let found: Vec<Choice> = rank(&entries, query).iter().map(|hit| entries[hit.entry].choice.clone()).collect();
            assert!(found.contains(&Choice::Command(command)), "{query} finds {command:?}");
        }
    }
    assert_ne!(first("hide the tab list"), Some(Choice::Command(Command::ToolbarHidden)), "and the pair that puts the list away is not taken for it");
}

#[test]
fn the_keywords_name_the_buttons_and_the_row() {
    for (command, _) in TOOLBAR {
        let words: Vec<&str> = command.keywords().split(' ').collect();
        for word in ["toolbar", "buttons", "lights", "chrome", "tabs"] {
            assert!(words.contains(&word), "{command:?} is found by {word}: {:?}", command.keywords());
        }
    }
}
