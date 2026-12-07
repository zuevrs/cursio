//! The row `Open macOS permissions`, the palette's door to the page of what macOS may ask for (Rex Beta's `Grant System Permissions...`): it is in the list once, is found by the words a person
//! would say for it and first for its own, opens no list of its own, can be given a key on the Keyboard page, and is a Mac's row alone, as the page is. Nothing here pins a word of the window:
//! the queries are the command's own title and single words of its keywords.
use super::*;

fn place(command: Command, query: &str) -> Option<usize> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).iter().position(|hit| entries[hit.entry].choice == Choice::Command(command))
}

#[test]
fn open_permissions_is_found_by_the_words_for_it_and_first_for_its_own() {
    for query in ["permissions", "privacy", "microphone", "accessibility", "grant"] {
        assert!(place(Command::OpenPermissions, query).is_some(), "found by {query:?}");
    }
    let own = Command::OpenPermissions.title().to_lowercase();
    assert_eq!(place(Command::OpenPermissions, &own), Some(0), "first for its own words: {own:?}");
}

#[test]
fn open_permissions_is_listed_once_opens_no_list_and_a_person_may_give_it_a_key() {
    assert_eq!(Command::ALL.iter().filter(|command| **command == Command::OpenPermissions).count(), 1);
    assert_eq!(Command::OpenPermissions.key_id(), None, "no key is written for it");
    assert_eq!(Command::OpenPermissions.shortcut(), None, "and none is given");
    assert!(!Command::OpenPermissions.opens_a_list());
    assert!(Command::OpenPermissions.has_rebindable_key(), "a row is made for it, so the Keyboard page can give it one");
}

#[test]
fn open_permissions_is_a_macs_row_because_a_windows_build_has_no_such_page() {
    assert!(Command::OpenPermissions.only_on_a_mac());
    assert!(!Command::OpenPermissions.listed_with(true, true), "Windows does not list it");
    assert!(Command::OpenPermissions.listed_with(false, true), "a Mac does");
}
