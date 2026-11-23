//! The palette's lines for a Thread as a file (`Import Thread...` and `Export Thread...`): each is found by the words a person would say for it and first for its own, has no key of its own and
//! opens no list of the palette (a dialog of the system is what it asks for).
use super::*;

fn place(command: Command, query: &str) -> Option<usize> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).iter().position(|hit| entries[hit.entry].choice == Choice::Command(command))
}

#[test]
fn import_thread_is_found_by_the_words_for_it_and_first_for_its_own() {
    // The keywords are searched one word at a time, so a person who looks for it by what it does types ONE of them; a phrase is found through the title.
    for query in ["import thread", "import", "load", "restore", "json", "saved"] {
        assert!(place(Command::ImportThread, query).is_some(), "found by {query:?}");
    }
    assert_eq!(place(Command::ImportThread, "import thread"), Some(0), "first for its own words");
}

#[test]
fn import_thread_is_a_command_with_no_key_and_no_list() {
    assert_eq!(Command::ALL.iter().filter(|command| **command == Command::ImportThread).count(), 1, "listed once");
    assert_eq!(Command::ImportThread.shortcut(), None);
    assert_eq!(Command::ImportThread.key_id(), None);
    assert!(!Command::ImportThread.opens_a_list(), "a dialog of the system is no list of the palette");
    assert!(Choice::Command(Command::ImportThread).key().is_some_and(|key| key.starts_with("cmd:")), "what a pick of it is kept by");
}

#[test]
fn export_thread_is_found_by_the_words_for_it_and_first_for_its_own() {
    for query in ["export thread", "export", "save", "download", "backup", "transcript"] {
        assert!(place(Command::ExportThread, query).is_some(), "found by {query:?}");
    }
    assert_eq!(place(Command::ExportThread, "export thread"), Some(0), "first for its own words");
}

#[test]
fn export_thread_is_a_command_with_no_key_and_no_list() {
    assert_eq!(Command::ALL.iter().filter(|command| **command == Command::ExportThread).count(), 1, "listed once");
    assert_eq!(Command::ExportThread.shortcut(), None);
    assert_eq!(Command::ExportThread.key_id(), None);
    assert!(!Command::ExportThread.opens_a_list(), "a dialog of the system is no list of the palette");
    assert!(Choice::Command(Command::ExportThread).key().is_some_and(|key| key.starts_with("cmd:")), "what a pick of it is kept by");
}

#[test]
fn export_thread_as_markdown_is_found_by_the_words_of_a_document() {
    for query in ["export thread as markdown", "markdown", "md", "document", "transcript", "export"] {
        assert!(place(Command::ExportThreadMarkdown, query).is_some(), "found by {query:?}");
    }
}

#[test]
fn export_thread_as_markdown_is_a_command_with_no_key_and_no_list() {
    assert_eq!(Command::ALL.iter().filter(|command| **command == Command::ExportThreadMarkdown).count(), 1, "listed once");
    assert_eq!(Command::ExportThreadMarkdown.shortcut(), None);
    assert_eq!(Command::ExportThreadMarkdown.key_id(), None);
    assert!(!Command::ExportThreadMarkdown.opens_a_list(), "a dialog of the system is no list of the palette");
    assert!(Choice::Command(Command::ExportThreadMarkdown).key().is_some_and(|key| key.starts_with("cmd:")), "what a pick of it is kept by");
}
