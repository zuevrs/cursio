//! `Copy version info` (build104, t4) in the palette: found by the words a person would say for it, and near the top for its own.
use super::*;

#[test]
fn the_words_a_person_would_say_find_it_and_its_own_words_put_it_first() {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    let place = |query: &str| rank(&entries, query).iter().position(|hit| entries[hit.entry].choice == Choice::Command(Command::CopyVersionInfo));
    for query in ["copy version", "version info", "version", "build", "macos", "about", "issue"] {
        assert!(place(query).is_some(), "found by {query:?}");
    }
    for query in ["copy version", "copy version info", "version info"] {
        assert_eq!(place(query), Some(0), "first for its own words: {query:?}");
    }
}

#[test]
fn it_is_a_command_of_the_palette_with_no_key_and_no_list() {
    assert!(Command::ALL.contains(&Command::CopyVersionInfo));
    assert_eq!(Command::ALL.iter().filter(|command| **command == Command::CopyVersionInfo).count(), 1);
    assert_eq!(Command::CopyVersionInfo.title(), "Copy version info");
    assert_eq!(Command::CopyVersionInfo.shortcut(), None);
    assert_eq!(Command::CopyVersionInfo.key_id(), None);
    assert!(!Command::CopyVersionInfo.opens_a_list());
    assert_eq!(Choice::Command(Command::CopyVersionInfo).key(), Some("cmd:Copy version info".to_string()));
}
