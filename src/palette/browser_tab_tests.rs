//! `New Browser tab` (`build294_browser_is_a_tab`): the palette's line for the Browser as a kind of tab, as `New Terminal` is the line for a shell. It is found by the words a
//! person would say for it and first for its own, has no key of its own and opens no list, and says in its words what the tab is.
use super::*;

fn place(command: Command, query: &str) -> Option<usize> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).iter().position(|hit| entries[hit.entry].choice == Choice::Command(command))
}

#[test]
fn new_browser_tab_is_found_by_the_words_for_it_and_first_for_its_own() {
    // The keywords are searched one word at a time, so a person who looks for the line by what it is types one of them; a phrase is found through the title.
    for query in ["new browser tab", "browser tab", "web", "website", "url", "chrome", "internet", "globe"] {
        assert!(place(Command::NewBrowserTab, query).is_some(), "found by {query:?}");
    }
    for query in ["new browser tab", "browser tab"] {
        assert_eq!(place(Command::NewBrowserTab, query), Some(0), "first for its own words: {query:?}");
    }
}

#[test]
fn new_browser_tab_is_a_line_with_no_key_and_no_list_that_is_in_the_palette_once() {
    assert_eq!(Command::ALL.iter().filter(|command| **command == Command::NewBrowserTab).count(), 1);
    assert_eq!(Command::NewBrowserTab.title(), "New Browser tab", "the line says the kind, with the capital that the Terminal and the Thread have");
    assert_eq!(Command::NewBrowserTab.shortcut(), None);
    assert_eq!(Command::NewBrowserTab.key_id(), None, "no key of its own: the tile of the new tab's page and this line are its ways in");
    assert!(!Command::NewBrowserTab.opens_a_list());
    assert_eq!(Choice::Command(Command::NewBrowserTab).key(), Some("cmd:New Browser tab".to_string()));
    // The two lines that make a tab of a kind that is no agent's are next to each other.
    let at = |wanted: Command| Command::ALL.iter().position(|command| *command == wanted).expect("a line of the palette");
    assert_eq!(at(Command::NewBrowserTab), at(Command::NewTerminal) + 1, "New Terminal, then New Browser tab");
}

#[test]
fn the_line_and_the_line_that_shows_the_card_are_both_found_by_the_browser_and_the_card_is_not_taken_for_the_tab() {
    // `Show the browser` (the `...` of the bar) stays while the card does, and is another line: a person who types `browser` is offered both.
    assert!(place(Command::Browser, "browser").is_some() && place(Command::NewBrowserTab, "browser").is_some());
    assert_ne!(Command::Browser.title(), Command::NewBrowserTab.title());
    assert!(Command::ALL.contains(&Command::Browser));
}
