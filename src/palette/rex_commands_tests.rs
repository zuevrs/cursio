//! The two commands that `build132_rex_small_parity` adds to the palette (b648, b649): `Split pane best fit` and `Copy settings path`. Each is found by the
//! words a person would say for it and first for its own, has no key of its own in the palette and opens no list.
use super::*;

fn place(command: Command, query: &str) -> Option<usize> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).iter().position(|hit| entries[hit.entry].choice == Choice::Command(command))
}

#[test]
fn split_pane_best_fit_is_found_by_the_words_for_it_and_first_for_its_own() {
    // The keywords are searched one word at a time (`loose`: the query with its spaces taken out has to begin one of their words), so a person who
    // looks for the command by what it does types ONE of them; a phrase is found through the title, as for every command.
    for query in ["split pane best fit", "best fit", "split best fit", "auto", "automatic", "wide", "tall"] {
        assert!(place(Command::SplitBestFit, query).is_some(), "found by {query:?}");
    }
    for query in ["split pane best fit", "best fit"] {
        assert_eq!(place(Command::SplitBestFit, query), Some(0), "first for its own words: {query:?}");
    }
}

#[test]
fn split_pane_best_fit_is_a_command_with_no_hint_in_the_palette_and_no_list() {
    // Its key is Command-Return in a terminal pane (`keymap/table.rs`, `split-best-fit`); the palette does not write it beside the row, because there Command-Return splits the row that is lit.
    assert!(Command::ALL.contains(&Command::SplitBestFit));
    assert_eq!(Command::ALL.iter().filter(|command| **command == Command::SplitBestFit).count(), 1);
    assert_eq!(Command::SplitBestFit.title(), "Split pane best fit");
    assert_eq!(Command::SplitBestFit.shortcut(), None);
    assert_eq!(Command::SplitBestFit.key_id(), None);
    assert!(!Command::SplitBestFit.opens_a_list());
    assert_eq!(Choice::Command(Command::SplitBestFit).key(), Some("cmd:Split pane best fit".to_string()));
}

#[test]
fn copy_settings_path_is_found_by_the_words_for_it_and_first_for_its_own() {
    // One word of the keywords, or a phrase of the title: see the same note in the test above.
    for query in ["copy settings path", "settings path", "config", "toml", "clipboard", "where"] {
        assert!(place(Command::CopySettingsPath, query).is_some(), "found by {query:?}");
    }
    for query in ["copy settings path", "settings path"] {
        assert_eq!(place(Command::CopySettingsPath, query), Some(0), "first for its own words: {query:?}");
    }
}

#[test]
fn copy_settings_path_is_a_command_with_no_key_and_no_list() {
    assert!(Command::ALL.contains(&Command::CopySettingsPath));
    assert_eq!(Command::ALL.iter().filter(|command| **command == Command::CopySettingsPath).count(), 1);
    // The word pin of its title is gone (it said `Copy settings path`; the command says `settings file` now, one name for the file everywhere): the key is the title in English, as it is for every command.
    assert_eq!(Command::CopySettingsPath.shortcut(), None);
    assert_eq!(Command::CopySettingsPath.key_id(), None);
    assert!(!Command::CopySettingsPath.opens_a_list());
    assert_eq!(Choice::Command(Command::CopySettingsPath).key(), Some(format!("cmd:{}", Command::CopySettingsPath.title())), "it is remembered by its English title");
}
