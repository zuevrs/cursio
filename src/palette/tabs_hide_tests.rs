//! The two commands that say how the list of the vertical tabs is shown (`tabs_hide`, build124 t2): `Hide the tab list until it is needed` and
//! `Always show the tab list`. Each says the state it goes to, none starts with `Toggle`, and the words a person types find them.
use super::*;

#[test]
fn the_two_commands_say_the_state_they_go_to_and_are_in_the_list() {
    assert_eq!(Command::HideTabListUntilNeeded.title(), "Hide the tab list until it is needed");
    assert_eq!(Command::AlwaysShowTabList.title(), "Always show the tab list");
    for command in [Command::HideTabListUntilNeeded, Command::AlwaysShowTabList] {
        assert!(Command::ALL.contains(&command), "{command:?} is in the list of commands");
        assert_eq!(command.title_while_on(), None, "{command:?} is one of a pair, each with its own title, and not a switch with two");
        assert!(!command.title().starts_with("Toggle"), "{command:?}");
        assert_eq!(command.shortcut(), None, "{command:?} has no key of its own");
    }
}

/// What the ranker puts first for a query, among every command.
fn first(query: &str) -> Option<Choice> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).first().map(|hit| entries[hit.entry].choice.clone())
}

#[test]
fn the_words_a_person_types_find_each_command_first() {
    // `build130_tab_list_one_list` added `Hide the tab list` and `Show the tab list` (the whole list put away): their own words find them, and the two
    // older commands are found by what only they say, `until` and `autohide` for the hiding one and `always` for the other.
    assert_eq!(first("hide the tab list"), Some(Choice::Command(Command::HideTabList)));
    assert_eq!(first("show the tab list"), Some(Choice::Command(Command::ShowTabList)));
    for query in ["hide the tab list until", "autohide"] {
        assert_eq!(first(query), Some(Choice::Command(Command::HideTabListUntilNeeded)), "{query}");
    }
    for query in ["always show the tab list", "always show tab list"] {
        assert_eq!(first(query), Some(Choice::Command(Command::AlwaysShowTabList)), "{query}");
    }
}

#[test]
fn the_words_of_the_list_and_of_the_drawer_find_both() {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    for query in ["sidebar", "drawer", "edge"] {
        let found: Vec<Choice> = rank(&entries, query).iter().map(|hit| entries[hit.entry].choice.clone()).collect();
        for command in [Command::HideTabListUntilNeeded, Command::AlwaysShowTabList] {
            assert!(found.contains(&Choice::Command(command)), "{query} finds {command:?}");
        }
    }
}

#[test]
fn the_keywords_of_each_name_the_setting_and_what_it_does() {
    for command in [Command::HideTabListUntilNeeded, Command::AlwaysShowTabList] {
        let words: Vec<&str> = command.keywords().split(' ').collect();
        for word in ["tab", "list", "sidebar", "hide", "show", "auto", "edge", "drawer", "vertical", "tabs"] {
            assert!(words.contains(&word), "{command:?} is found by {word}: {:?}", command.keywords());
        }
    }
}

#[test]
fn neither_command_opens_a_list() {
    for command in [Command::HideTabListUntilNeeded, Command::AlwaysShowTabList] {
        assert!(!command.opens_a_list(), "{command:?} does its work when it is chosen");
    }
}

#[test]
fn the_pair_that_puts_the_whole_list_away_says_the_state_it_goes_to_and_is_found_by_the_words_of_its_button() {
    for (command, title) in [(Command::HideTabList, "Hide the tab list"), (Command::ShowTabList, "Show the tab list")] {
        assert_eq!(command.title(), title);
        assert!(Command::ALL.contains(&command), "{command:?} is in the list of commands");
        assert_eq!(command.title_while_on(), None, "{command:?} is one of a pair, each with its own title, and not a switch with two");
        assert_eq!(command.shortcut(), None, "{command:?} has no key of its own");
        assert!(!command.opens_a_list(), "{command:?} does its work when it is chosen");
        let words: Vec<&str> = command.keywords().split(' ').collect();
        for word in ["tab", "tabs", "list", "sidebar", "away", "button"] {
            assert!(words.contains(&word), "{command:?} is found by {word}: {:?}", command.keywords());
        }
    }
}
