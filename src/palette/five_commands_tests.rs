//! The five commands that his b4163 added to the palette in this window's own words: `Focus filter`, `Refresh sessions`, `Set update channel...`, `Set update automation...` and `Copy diagnostics report`. Each is listed once, has no key of
//! its own, and is found by its own words and by one word of what it does; only the two that pick a value have the chevron and a page. `Collapse other projects` is a row that stands already, as `Fold all projects`.
//! Nothing here pins a word of the window: the queries are the command's own title and single words of its keywords.
use super::*;

const FIVE: [Command; 5] = [Command::FocusFilter, Command::RefreshSessions, Command::SetUpdateChannel, Command::SetUpdateAutomation, Command::CopyDebugInfo];

fn place(command: Command, query: &str) -> Option<usize> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).iter().position(|hit| entries[hit.entry].choice == Choice::Command(command))
}

#[test]
fn each_of_the_five_is_listed_once_has_no_key_and_is_found_first_by_its_own_words() {
    for command in FIVE {
        assert_eq!(Command::ALL.iter().filter(|each| **each == command).count(), 1, "{command:?} is listed once");
        assert_eq!(command.key_id(), None, "{command:?} has no key of its own");
        assert_eq!(command.shortcut(), None, "{command:?}");
        assert!(!command.keywords().trim().is_empty(), "{command:?} has words to be found by");
        let own = command.title().trim_end_matches('.').to_lowercase();
        assert_eq!(place(command, &own), Some(0), "first for its own words: {own:?}");
    }
}

#[test]
fn one_word_of_what_each_does_finds_it() {
    for (command, words) in [
        (Command::FocusFilter, ["funnel", "narrow", "foot"]),
        (Command::RefreshSessions, ["reload", "rescan", "earlier"]),
        (Command::SetUpdateChannel, ["beta", "preview", "stable"]),
        (Command::SetUpdateAutomation, ["automatic", "install", "download"]),
        (Command::CopyDebugInfo, ["diagnostics", "paste", "doctor"]),
    ] {
        for query in words {
            assert!(place(command, query).is_some(), "{command:?} is found by {query:?}");
        }
    }
}

#[test]
fn only_the_two_that_pick_a_value_have_the_chevron_and_a_page() {
    for command in FIVE {
        let list = matches!(command, Command::SetUpdateChannel | Command::SetUpdateAutomation);
        assert_eq!(command.opens_a_list(), list, "{command:?}");
        assert_eq!(command.values_page().is_some(), list, "{command:?}");
    }
}

/// The row that Rex Beta calls `Collapse Other Projects` stands already: `Fold other projects` (it was `Fold all projects`, a name that said the opposite of what it does) folds every project but the one of the tab in front, and the words of the other name find it.
#[test]
fn collapse_other_projects_is_the_fold_that_stands_already_and_its_words_find_it() {
    assert_eq!(Command::ALL.iter().filter(|each| **each == Command::FoldAllProjects).count(), 1);
    for query in ["collapse", "other", "fold"] {
        assert!(place(Command::FoldAllProjects, query).is_some(), "found by {query:?}");
    }
}
