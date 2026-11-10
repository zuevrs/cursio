//! The palette on Windows (`build208_win_words_and_dead_rows`, w3): no row of the list that a Windows window shows names a Dock, a menu bar or the
//! Mac. A row that only a Mac can do (a bar that opens over every app, a frame round the screen, the Dock icon that goes) is not offered there, and
//! the list of a Mac is the list it was.

use super::*;
use crate::config::Config;
use crate::settings_ui::switches;

// The words of a Mac in a line, if there are any: the one reading of them that the lint of the screens uses (`win_rules::mac_words_tests`). The keys that a Mac calls Option and
// Command are the words of the key map, which says them for the system (`keymap`), and are not read here.
use crate::win_rules::mac_words_tests::names_the_mac as names_a_mac;

#[test]
fn no_row_of_the_palette_that_windows_lists_names_a_dock_a_menu_bar_or_the_mac() {
    let mut named = Vec::new();
    for command in Command::ALL.iter().filter(|command| command.listed_when(true)) {
        for line in [Some(command.title()), command.title_while_on(), command.detail()].into_iter().flatten() {
            if let Some(word) = names_a_mac(line) {
                named.push(format!("{command:?}: `{line}` says {word}"));
            }
        }
    }
    assert!(named.is_empty(), "rows of the palette of Windows that name a Mac: {named:#?}");
}

#[test]
fn the_commands_that_only_a_mac_can_do_are_these_and_windows_lists_every_other_row() {
    let only: Vec<Command> = Command::ALL.iter().copied().filter(|command| command.only_on_a_mac()).collect();
    let expected = [
        Command::PointAtScreen,
        Command::ToggleGlass,
        Command::RailOverFullScreen,
        Command::QuickEntry,
        Command::ToggleSecureKeyboardEntry,
        Command::ChangeInterfaceStyle,
    ];
    for command in expected {
        assert!(only.contains(&command), "{command:?} does nothing on Windows, and the table says so");
    }
    assert_eq!(only.len(), expected.len(), "no other row is flagged: {only:?}");
    for command in Command::ALL {
        assert_eq!(command.listed_when(true), !command.only_on_a_mac(), "{command:?}: Windows lists every row but the Mac's own");
        assert_eq!(command.listed_when(false), !command.stands_in_for_the_menu(), "{command:?}: a Mac's palette is the list it was");
        assert!(!(command.only_on_a_mac() && command.stands_in_for_the_menu()), "{command:?}: a row is a Mac's own or a stand-in for its menu, not both");
    }
}

#[test]
fn the_switch_rows_of_windows_leave_out_those_that_only_a_mac_has_and_a_mac_has_them_all() {
    let config = Config::default();
    let mac = switches::facts_as(false, &config);
    let windows = switches::facts_as(true, &config);
    assert_eq!(mac, switches::facts(&config), "the window of a test says a Mac's words");
    let left_out: Vec<&str> = mac.iter().filter(|fact| !windows.iter().any(|kept| kept.id == fact.id)).map(|fact| fact.id.as_str()).collect();
    // Mended to the NEW fact (build209, n5 and n6): the protection of password prompts is a Mac's alone, and the Dock badge is not. On Windows the number is laid over
    // the button on the taskbar, so its switch is a command there too (it was the second of two that Windows left out).
    assert_eq!(left_out, ["auto-secure-input"], "the protection of password prompts is a Mac's alone");
    assert_eq!(windows.len(), mac.len() - 1);
    for fact in windows.iter().filter(|fact| fact.id != "dock-badge") {
        for line in [fact.title.as_str(), fact.words.as_str()] {
            assert_eq!(names_a_mac(line), None, "{}: `{line}` names a Mac on Windows", fact.id);
        }
    }
    // The one switch that does name a Dock there is the Dock badge's, under the name of its row on the Notifications page, which Windows keeps (the lint of the palette,
    // `win_rules::mac_words_tests`, holds it to that with a reason).
    for fact in mac.iter().filter(|fact| fact.id == "dock-badge") {
        assert_eq!(names_a_mac(&fact.title), Some("dock"), "a Mac's row says what it is");
        assert!(windows.contains(fact), "Windows has the same switch of the Dock badge, in the same words");
    }
}
