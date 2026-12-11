//! The rows that stand in for the Mac's menu bar (`build177_win_keys_fonts_and_look`, t4): Windows has no menu bar, so these rows are its door to the lines of
//! the menu that nothing else in the window opens. They are listed there and nowhere else, so that a Mac's palette is the list it was; each says the words of its
//! menu line in the palette's sentence case and has no key of its own.
use super::*;

const STAND_IN: [(Command, &str); 6] = [
    (Command::About, "About Cursio"),
    (Command::Minimize, "Minimize"),
    (Command::ZoomWindow, "Zoom window"),
    (Command::NextComputer, "Next computer"),
    (Command::PreviousComputer, "Previous computer"),
    (Command::OpenConfigFile, "Open settings file"),
];

#[test]
fn the_rows_that_stand_in_for_the_mac_menu_are_listed_on_windows_and_nowhere_else() {
    for command in Command::ALL {
        let stands_in = STAND_IN.iter().any(|(row, _)| row == command);
        assert_eq!(command.stands_in_for_the_menu(), stands_in, "{command:?}");
        // Windows lists every stand-in, and every other row too but the ones that only a Mac can do (`mac_only_tests`). Mended with build266: this is the list where the glass can be
        // worn (`listed_with`); a Windows that cannot leaves out the two rows of the glass as well, which `mac_only_tests` counts.
        assert_eq!(command.listed_with(true, true), !command.only_on_a_mac(), "{command:?}: Windows lists every row that is not a Mac's own");
        assert_eq!(command.listed_when(false), !stands_in, "{command:?}: a Mac's palette is the list it was");
    }
}

#[test]
fn each_row_says_the_words_of_its_menu_line_is_found_by_them_and_has_no_key_of_its_own() {
    for (command, title) in STAND_IN {
        assert!(Command::ALL.contains(&command), "{command:?} is a row of the palette");
        assert_eq!(command.title(), title);
        assert_eq!(Command::ALL.iter().filter(|row| row.title() == title).count(), 1, "{title}: one row");
        for word in title.to_lowercase().split(' ') {
            assert!(command.keywords().contains(word), "{title}: the word `{word}` finds it: {}", command.keywords());
        }
        assert_eq!(command.shortcut(), None, "{command:?}: its keys are the menu line's and the Keyboard page's, not the row's");
    }
}
