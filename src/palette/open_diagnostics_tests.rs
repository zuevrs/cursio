//! The row `Open diagnostics` that Rex Beta's palette has and ours had no way to (its key is Shift-Command-comma, `cmd+shift+,` there): it is in the list once, is found by the
//! words a person would say for it and first for its own, opens no list of its own, and has the key of its row in the table of keys.
use super::*;

fn place(command: Command, query: &str) -> Option<usize> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).iter().position(|hit| entries[hit.entry].choice == Choice::Command(command))
}

#[test]
fn open_diagnostics_is_found_by_the_words_for_it_and_first_for_its_own() {
    // The keywords are searched one word at a time, and a phrase is found through the title (see `rex_commands_tests`).
    for query in ["open diagnostics", "diagnostics", "diagnose", "doctor", "health", "logs"] {
        assert!(place(Command::OpenDiagnostics, query).is_some(), "found by {query:?}");
    }
    for query in ["open diagnostics", "diagnostics"] {
        assert_eq!(place(Command::OpenDiagnostics, query), Some(0), "first for its own words: {query:?}");
    }
}

#[test]
fn open_diagnostics_has_the_key_of_its_row_and_opens_no_list() {
    assert_eq!(Command::ALL.iter().filter(|command| **command == Command::OpenDiagnostics).count(), 1);
    assert_eq!(Command::OpenDiagnostics.title(), "Open diagnostics");
    assert_eq!(Command::OpenDiagnostics.key_id(), Some("open-diagnostics"));
    assert!(Command::OpenDiagnostics.has_rebindable_key(), "a person may give it another key on the Keyboard page");
    assert!(!Command::OpenDiagnostics.opens_a_list());
    assert_eq!(Choice::Command(Command::OpenDiagnostics).key(), Some("cmd:Open diagnostics".to_string()));
}
