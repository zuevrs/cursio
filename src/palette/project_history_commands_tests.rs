//! The four rows that hold a walk to one project (`Back in project`, `Go to recent tab in project`, `Focus back in project`: Rex Beta's `Go Back One Tab in Session`, `Go to Recent Tab in Session` and
//! `Go Back One Pane in Session`) or name it (`Rename project...`: its `Rename Session`): each is listed once, has no key of its own but can be given one on the Keyboard page, is found first by its own
//! words and by a word of what it does, and only the last asks a question, which is why only its title ends with the ellipsis. Nothing here pins a word of the window: the queries are the commands' own
//! titles and single words of their keywords.
use super::*;

/// The commands of this file, and whether a question follows them (the chevron of a title that ends with the ellipsis).
const COMMANDS: [(Command, bool); 4] = [
    (Command::BackInProject, false),
    (Command::GoToRecentTabInProject, false),
    (Command::FocusBackInProject, false),
    (Command::RenameProject, true),
];

fn place(command: Command, query: &str) -> Option<usize> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).iter().position(|hit| entries[hit.entry].choice == Choice::Command(command))
}

#[test]
fn each_is_listed_once_has_no_key_of_its_own_opens_no_list_and_may_be_given_a_key() {
    for (command, asks) in COMMANDS {
        assert_eq!(Command::ALL.iter().filter(|each| **each == command).count(), 1, "{command:?} is listed once");
        assert_eq!(command.key_id(), None, "{command:?} writes no key of its own");
        assert_eq!(command.shortcut(), None, "{command:?} is given none");
        assert!(!command.opens_a_list(), "{command:?} opens no list: the walks move and the question is a line");
        assert!(command.has_rebindable_key(), "{command:?} has a row made for it, so the Keyboard page can give it a key");
        assert!(!command.only_on_a_mac(), "{command:?} is a row of every platform");
        assert_eq!(command.title().ends_with('\u{2026}'), asks, "{command:?}: a title says by its ellipsis that a question comes next");
    }
}

#[test]
fn each_is_found_first_by_its_own_words_and_by_a_word_of_what_it_does() {
    for (command, words) in [
        (Command::BackInProject, ["history", "undo", "visited"]),
        (Command::GoToRecentTabInProject, ["toggle", "alternate", "swap"]),
        (Command::FocusBackInProject, ["walk", "older", "step"]),
        (Command::RenameProject, ["name", "called", "label"]),
    ] {
        let own = command.title().to_lowercase();
        assert_eq!(place(command, &own), Some(0), "first for its own words: {own:?}");
        for word in words {
            assert!(place(command, word).is_some(), "{command:?} is found by {word:?}");
        }
    }
}

#[test]
fn the_rows_that_were_first_before_them_still_are() {
    // `Go to a project` is first for `project`; the four have the word in their titles. Titles that have the word compare by their length (a tenth of the letters is the cost) and then by their place in
    // the list, so none of these may be shorter than ten letters, and they stand after the row that opens the list.
    assert_eq!(place(Command::Projects, "project"), Some(0));
    for (command, _) in COMMANDS {
        assert!(command.title().chars().count() >= 10, "{command:?}: a title shorter than ten letters costs nothing for its length and would come before the row that opens the list of projects");
        assert!(place(command, "project").is_some_and(|at| at > 0), "{command:?} does not stand first for the word `project`");
    }
}
