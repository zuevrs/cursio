//! The three commands that move the tab in front to another project (b4266: `Move tab to project...`, `Move tab to previous project`, `Move tab to next project`) and the way b4261's name for the tab list's filter, `Focus Tab Filter`, finds the
//! command that stands since b4163 as `Focus filter`. Each new command is listed once and has no key of its own; only the first opens a page; each is found first by its own words and by one word of what it does.
//! Nothing here pins a word of the window: the queries are the commands' own titles and single words of their keywords.
use super::*;

const THREE: [Command; 3] = [Command::MoveTabToProject, Command::MoveTabToPreviousProject, Command::MoveTabToNextProject];

fn place(command: Command, query: &str) -> Option<usize> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).iter().position(|hit| entries[hit.entry].choice == Choice::Command(command))
}

#[test]
fn each_of_the_three_is_listed_once_has_no_key_of_its_own_and_is_found_first_by_its_own_words() {
    for command in THREE {
        assert_eq!(Command::ALL.iter().filter(|each| **each == command).count(), 1, "{command:?} is listed once");
        assert_eq!(command.key_id(), None, "{command:?} has no key of its own");
        assert_eq!(command.shortcut(), None, "{command:?}");
        let own = command.title().trim_end_matches('.').to_lowercase();
        assert_eq!(place(command, &own), Some(0), "first for its own words: {own:?}");
    }
}

#[test]
fn one_word_of_what_each_does_finds_it() {
    for command in THREE {
        for query in ["join", "send", "group"] {
            assert!(place(command, query).is_some(), "{command:?} is found by {query:?}");
        }
    }
}

#[test]
fn only_the_first_opens_a_page() {
    assert!(Command::MoveTabToProject.opens_a_list());
    assert!(!Command::MoveTabToPreviousProject.opens_a_list());
    assert!(!Command::MoveTabToNextProject.opens_a_list());
}

/// The ask of b4261 names the filter of the tab list `Focus Tab Filter`: the command stands as `Focus filter`, and the words of the other name (the word `tab` is one of its keywords) find it before any other.
#[test]
fn the_words_focus_tab_filter_find_focus_filter_first() {
    assert_eq!(place(Command::FocusFilter, "focus tab filter"), Some(0));
}
