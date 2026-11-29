//! The commands that came with the palette's typed question, its lists of values and its page of keys: each is listed once, is found by the words a person would say for it and first for its
//! own, and has the chevron and the key that it should. Nothing here pins a word of the window: the queries are the command's own title, as it is written, and single words of its list.
use super::*;

fn place(command: Command, query: &str) -> Option<usize> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).iter().position(|hit| entries[hit.entry].choice == Choice::Command(command))
}

#[test]
fn each_is_listed_once_and_found_by_the_words_for_it_and_first_for_its_own() {
    // The keywords are searched one word at a time, so a person who looks for a command by what it does types ONE of them; a phrase is found through the title.
    for (command, words) in [
        (Command::ChangeLineHeight, ["spacing", "leading", "percent"]),
        (Command::ChangeFontWeight, ["bold", "light", "style"]),
        (Command::ChangeSoundVolume, ["volume", "louder", "quieter"]),
        (Command::ChangeNoticePosition, ["notification", "corner", "banner"]),
        (Command::ChangeFontStyle, ["italic", "bold", "style"]),
        (Command::ShowKeyboardShortcuts, ["keys", "cheat", "help"]),
        (Command::PinQuickTerminalTo, ["edge", "quake", "dropdown"]),
    ] {
        assert_eq!(Command::ALL.iter().filter(|each| **each == command).count(), 1, "{command:?} is listed once");
        for query in words {
            assert!(place(command, query).is_some(), "{command:?} is found by {query:?}");
        }
        let own = command.title().trim_end_matches('.').to_lowercase();
        assert_eq!(place(command, &own), Some(0), "first for its own words: {own:?}");
    }
}

#[test]
fn the_chevron_and_the_key_are_where_they_belong() {
    // It asks for a number and lists nothing, so its row has no chevron; the lists of values do, and none of them has a key of its own.
    assert!(!Command::ChangeLineHeight.opens_a_list());
    let lists = [Command::ChangeFontWeight, Command::ChangeSoundVolume, Command::ChangeNoticePosition, Command::ChangeFontStyle, Command::PinQuickTerminalTo];
    assert!(lists.iter().all(|command| command.opens_a_list()));
    for command in lists.into_iter().chain([Command::ChangeLineHeight]) {
        assert_eq!(command.key_id(), None, "{command:?}");
        assert_eq!(command.shortcut(), None, "{command:?}");
    }
    // The page of the keys is a list too, and its key is the one of its row of the table, as the palette and the menus say it.
    assert!(Command::ShowKeyboardShortcuts.opens_a_list());
    assert_eq!(Command::ShowKeyboardShortcuts.key_id(), Some("show-keyboard-shortcuts"));
    assert!(crate::keymap::table::row_of("show-keyboard-shortcuts").is_some());
    assert_eq!(Command::ShowKeyboardShortcuts.shortcut(), crate::keymap::live::hint("show-keyboard-shortcuts"));
    assert!(Command::ShowKeyboardShortcuts.shortcut().is_some(), "its key is on its row");
}
