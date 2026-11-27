//! The two palette words of `nav_buttons` (b4145, Rex Beta's `Show Back and Forward Buttons`): ONE command that says the state it goes to, as `Show activity in tabs` does. It is in the list once, has
//! no key of its own (the keys that go back and forward are `Back` and `Forward`, which were there first), and the words a person types find it. What it does to the window is read in
//! `workspace/nav_buttons_tests.rs`.
use super::*;

#[test]
fn one_command_says_the_state_it_goes_to_is_in_the_list_once_and_has_no_key_of_its_own() {
    let command = Command::NavButtons;
    let off = command.title().to_lowercase();
    let on = command.title_while_on().expect("it has a title for each state").to_lowercase();
    assert!(off.starts_with("show") && off.contains("back and forward buttons"), "while the buttons are off it offers to show them: {off}");
    assert!(on.starts_with("hide") && on.contains("back and forward buttons"), "while they are on it offers to hide them: {on}");
    assert_eq!(Command::ALL.iter().filter(|other| **other == command).count(), 1, "it is in the list of commands, once");
    assert!(!command.title().starts_with("Toggle"));
    assert_eq!(command.shortcut(), None, "a command of the palette alone has no key");
    assert!(!command.opens_a_list(), "it does its work when it is chosen");
}

/// The first few that the ranker puts forward for a query, among every command.
fn found(query: &str) -> Vec<Choice> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).iter().take(3).map(|hit| entries[hit.entry].choice.clone()).collect()
}

#[test]
fn the_words_of_each_state_find_the_command_among_the_first() {
    let command = Choice::Command(Command::NavButtons);
    for query in [Command::NavButtons.title(), Command::NavButtons.title_while_on().unwrap_or_default()] {
        assert!(found(query).contains(&command), "{query:?} finds it: {:?}", found(query));
    }
    assert_eq!(found(Command::NavButtons.title()).first(), Some(&command), "the title of the state it is in is found first");
}

#[test]
fn the_keywords_name_what_it_does_and_its_titles_are_no_other_commands() {
    let words: Vec<&str> = Command::NavButtons.keywords().split(' ').collect();
    for word in ["show", "hide", "back", "forward", "buttons", "capsule", "chevrons", "history"] {
        assert!(words.contains(&word), "it is found by {word}: {:?}", Command::NavButtons.keywords());
    }
    for other in Command::ALL.iter().filter(|other| **other != Command::NavButtons) {
        assert_ne!(other.title(), Command::NavButtons.title(), "{other:?}");
        assert_ne!(other.title_while_on(), Command::NavButtons.title_while_on(), "{other:?}");
        assert_ne!(Some(other.title()), Command::NavButtons.title_while_on(), "{other:?}");
    }
}
