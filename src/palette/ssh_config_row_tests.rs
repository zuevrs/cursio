//! The palette's `Open SSH config file` (b3581): a command of the palette alone, found by the words of the file and by the ones that Rex Beta's own line has, with no key and no list. What it does is
//! pinned beside the window (`workspace/ssh_config_command_tests.rs`).
use super::*;

/// What the ranker puts first for a query, among every command.
fn first(query: &str) -> Option<Choice> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).first().map(|hit| entries[hit.entry].choice.clone())
}

#[test]
fn the_command_is_in_the_list_once_has_no_key_and_does_its_work_when_it_is_chosen() {
    assert_eq!(Command::ALL.iter().filter(|command| **command == Command::OpenSshConfig).count(), 1, "it is in the list of commands, once");
    assert_eq!(Command::OpenSshConfig.shortcut(), None, "a command of the palette alone has no key");
    assert!(!Command::OpenSshConfig.opens_a_list());
    assert!(!Command::OpenSshConfig.only_on_a_mac(), "the file of ssh is on every computer that has ssh");
    assert!(!Command::OpenSshConfig.stands_in_for_the_menu(), "it is not a line of the menu bar, so every palette lists it");
}

#[test]
fn the_words_of_the_file_find_it_first_and_the_older_command_keeps_its_own() {
    for query in ["open ssh config file", "ssh configuration file"] {
        assert_eq!(first(query), Some(Choice::Command(Command::OpenSshConfig)), "{query}");
    }
    // MENDED to the new fact: the settings file of Cursio is `Open settings file` now, so it is its own words that find it first, and `open ssh config file` is still the ssh file's own.
    assert_eq!(first("open settings file"), Some(Choice::Command(Command::OpenConfigFile)), "the settings file of Cursio is not taken by the ssh file's command");
}
