//! The commands of the palette for the room round the text of a pane and what fills it (`Change horizontal padding...`, `Change vertical padding...`, b5143; `Change padding fill...`, b5144) and the row for the import of
//! a whole other terminal (`Import from another terminal...`, b5145: the dialog that `Import theme file...` opened until that row took ONE file): each is listed once, has no key of its own, is found by the words for
//! what it does and first for its own title, and has the chevron only where a list comes next (the two paddings ask for a number, as `Change character spacing...` does). Nothing here pins a word of the window: the
//! queries are the command's own title as it is written, and single words of what it does.
use super::*;

/// The commands of this file, and whether a list comes after them: the fill is a list of three words, the paddings ask for a number and the import opens a dialog.
const COMMANDS: [(Command, bool); 4] = [
    (Command::ChangeHorizontalPadding, false),
    (Command::ChangeVerticalPadding, false),
    (Command::ChangePaddingFill, true),
    (Command::ImportFromTerminal, false),
];

fn place(command: Command, query: &str) -> Option<usize> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).iter().position(|hit| entries[hit.entry].choice == Choice::Command(command))
}

#[test]
fn each_is_listed_once_has_no_key_and_has_the_chevron_only_where_a_list_comes_next() {
    for (command, list) in COMMANDS {
        assert_eq!(Command::ALL.iter().filter(|each| **each == command).count(), 1, "{command:?} is listed once");
        assert_eq!(command.key_id(), None, "{command:?} has no key of its own");
        assert_eq!(command.shortcut(), None, "{command:?}");
        assert_eq!(command.opens_a_list(), list, "{command:?}");
        assert!(!command.is_setting(), "{command:?} is written by hand and is no switch that `set ` lists");
        assert!(command.title().ends_with('\u{2026}'), "{command:?} asks, lists or opens a dialog, and its title says so: {}", command.title());
        assert_eq!(Choice::Command(command).key(), Some(format!("cmd:{}", command.title())), "{command:?} is remembered by its English title");
    }
    // The fill is a list of a few values and has a page of its words; the others have none.
    for (command, has_page) in
        [(Command::ChangePaddingFill, true), (Command::ChangeHorizontalPadding, false), (Command::ChangeVerticalPadding, false), (Command::ImportFromTerminal, false)]
    {
        assert_eq!(command.values_page().is_some(), has_page, "{command:?}");
    }
}

#[test]
fn each_is_found_by_the_words_for_what_it_does_and_first_for_its_own() {
    // The keywords are searched one word at a time, so a person who looks for a command by what it does types ONE of them; a phrase is found through the title.
    for (command, words) in [
        // Rex Beta's `Padding fill` is found by what its three words are called there: off, automatic, always.
        (Command::ChangePaddingFill, ["fill", "extend", "automatic"]),
        (Command::ChangeHorizontalPadding, ["margin", "gutter", "sides"]),
        (Command::ChangeVerticalPadding, ["margin", "bottom", "inset"]),
        (Command::ImportFromTerminal, ["migrate", "wezterm", "alacritty"]),
    ] {
        for query in words {
            assert!(place(command, query).is_some(), "{command:?} is found by {query:?}");
        }
        let own = command.title().trim_end_matches('.').to_lowercase();
        assert_eq!(place(command, &own), Some(0), "first for its own words: {own:?}");
    }
}

#[test]
fn the_two_paddings_are_told_apart_by_the_side_in_their_own_words() {
    assert_eq!(place(Command::ChangeHorizontalPadding, "horizontal padding"), Some(0), "the sides");
    assert_eq!(place(Command::ChangeVerticalPadding, "vertical padding"), Some(0), "the bottom");
    // The other side's own word does not bring the first up as the first answer: a person who types `vertical` wants the vertical room.
    assert_ne!(place(Command::ChangeHorizontalPadding, "vertical padding"), Some(0));
    assert_ne!(place(Command::ChangeVerticalPadding, "horizontal padding"), Some(0));
}

// `Import from another terminal...` took over what `Import theme file...` was found by for the other terminals (the file row says a file, the terminal row says a terminal): the words of the terminals
// find it, and the words of a file find the file's row.
#[test]
fn the_words_of_the_other_terminals_find_the_dialog_and_the_words_of_a_file_find_the_file() {
    for query in ["wezterm", "alacritty", "iterm2", "migrate", "another terminal"] {
        assert!(place(Command::ImportFromTerminal, query).is_some(), "the dialog of a whole terminal is found by {query:?}");
    }
    for query in ["itermcolors", "theme file", "scheme"] {
        assert!(place(Command::ImportThemeFile, query).is_some(), "the row that takes one file is found by {query:?}");
    }
    assert_eq!(place(Command::ImportThemeFile, "wezterm"), None, "a WezTerm's whole config is no theme file: the words of that terminal belong to the dialog");
}
