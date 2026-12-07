//! The three rows that walk from one project to another (`Next project`, `Previous project` and `Go to recent project`: Rex Beta's `Next Session`, `Previous Session` and `Go to Recent Session`): each is
//! listed once, has no key of its own but can be given one on the Keyboard page, opens no list, is found first by its own words and by a word of what it does, and none of them takes the first place of
//! the row that was first for `project` before them. Nothing here pins a word of the window: the queries are the commands' own titles and single words of their keywords.
use super::*;

const WALKS: [Command; 3] = [Command::NextProject, Command::PreviousProject, Command::GoToRecentProject];

fn place(command: Command, query: &str) -> Option<usize> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).iter().position(|hit| entries[hit.entry].choice == Choice::Command(command))
}

#[test]
fn each_walk_is_listed_once_has_no_key_of_its_own_opens_no_list_and_may_be_given_a_key() {
    for command in WALKS {
        assert_eq!(Command::ALL.iter().filter(|each| **each == command).count(), 1, "{command:?} is listed once");
        assert_eq!(command.key_id(), None, "{command:?} writes no key of its own");
        assert_eq!(command.shortcut(), None, "{command:?} is given none");
        assert!(!command.opens_a_list(), "{command:?} opens no list");
        assert!(command.has_rebindable_key(), "{command:?} has a row made for it, so the Keyboard page can give it a key");
        assert!(!command.only_on_a_mac(), "{command:?} is a row of every platform: a project is one everywhere");
    }
}

#[test]
fn each_walk_is_found_first_by_its_own_words_and_by_a_word_of_what_it_does() {
    for (command, words) in [
        (Command::NextProject, ["walk", "cycle", "forward"]),
        (Command::PreviousProject, ["walk", "cycle", "back"]),
        (Command::GoToRecentProject, ["toggle", "return", "back"]),
    ] {
        let own = command.title().to_lowercase();
        assert_eq!(place(command, &own), Some(0), "first for its own words: {own:?}");
        for word in words {
            assert!(place(command, word).is_some(), "{command:?} is found by {word:?}");
        }
    }
}

#[test]
fn the_row_that_was_first_for_project_still_is() {
    // The walks have `project` in their titles. The titles that have the word compare by their length (a tenth of the letters is the cost) and then by their place in the list, so a walk
    // must not come before `Go to a project`; a title of nine letters or fewer would, and none of the three is as short.
    assert_eq!(place(Command::Projects, "project"), Some(0));
    for command in WALKS {
        assert!(command.title().chars().count() >= 10, "{command:?}: a title shorter than ten letters costs nothing for its length and would come before the row that opens the list of projects");
        assert!(place(command, "project").is_some_and(|at| at > 0), "{command:?} does not stand first for the word `project`");
    }
}
