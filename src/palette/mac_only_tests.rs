//! The palette on Windows (`build208_win_words_and_dead_rows`, w3): no row of the list that a Windows window shows names a Dock, a menu bar or the
//! Mac. A row that only a Mac can do (a bar that opens over every app, a frame round the screen, the Dock icon that goes) is not offered there, and
//! the list of a Mac is the list it was.

use super::*;
use crate::config::Config;
use crate::settings_ui::switches;

// The words of a Mac in a line, if there are any: the one reading of them that the lint of the screens uses (`win_rules::mac_words_tests`). The keys that a Mac calls Option and
// Command are the words of the key map, which says them for the system (`keymap`), and are not read here.
use crate::win_rules::mac_words_tests::names_the_mac as names_a_mac;

/// The rows whose line says `Dock` in the plain sense of putting a floating pane back into its split (`Dock pane`), which is no Dock of a Mac: the word of a pane's own menu, which a Windows
/// window has too. Only the word `dock` of these rows is let by; any other word of a Mac in them is still found.
const DOCKS_A_PANE: [Command; 1] = [Command::ReturnPaneToSplit];

#[test]
fn no_row_of_the_palette_that_windows_lists_names_a_dock_a_menu_bar_or_the_mac() {
    let mut named = Vec::new();
    // Every row that a Windows can list: the two of the glass too, which a window of a test never lists (it asks the system what it can wear, and a test is told it can wear nothing)
    // but a Windows that blurs what is behind a window does (`listed_with`; mended with build266, so that the lint holds the words of those two rows as it did).
    for command in Command::ALL.iter().filter(|command| command.listed_with(true, true)) {
        for line in [Some(command.title()), command.title_while_on(), command.detail()].into_iter().flatten() {
            if let Some(word) = names_a_mac(line) {
                // Mended to the NEW fact (`Dock pane`, the verb of the float menus and the way back of `Float pane`): its `Dock` is a pane's, not the Mac's.
                if word == "dock" && DOCKS_A_PANE.contains(command) {
                    continue;
                }
                named.push(format!("{command:?}: `{line}` says {word}"));
            }
        }
    }
    assert!(named.is_empty(), "rows of the palette of Windows that name a Mac: {named:#?}");
}

#[test]
fn the_commands_that_only_a_mac_can_do_are_these_and_windows_lists_every_other_row() {
    let only: Vec<Command> = Command::ALL.iter().copied().filter(|command| command.only_on_a_mac()).collect();
    // Mended to the NEW fact (build266): four rows are a Mac's alone, and not six. The two rows of the glass (`Enable translucent window`, `Change interface style...`) came off
    // the list once Windows could wear the glass (`build213`); they are held back on a Windows that cannot (`needs_the_glass`, counted by the test below).
    // Mended to the NEW fact (b3544): five. Quick Look is the Mac's own panel, so its row is not offered on Windows.
    // Mended to the NEW fact (the Quick Terminal): nine. The panel is a window of the system's own kind that floats over every app, so its four lines are not offered on Windows.
    // Mended to the NEW fact (`Open macOS permissions`): ten. The page of what macOS may ask for is not in the settings of a Windows build, so its line is not offered there.
    let expected = [
        Command::PointAtScreen,
        Command::RailOverFullScreen,
        Command::QuickEntry,
        Command::ToggleSecureKeyboardEntry,
        Command::QuickLook,
        Command::ShowQuickTerminal,
        Command::ChangeQuickTerminalDisplay,
        Command::PinQuickTerminalTo,
        Command::KeepQuickTerminalOnTop,
        Command::OpenPermissions,
    ];
    for command in expected {
        assert!(only.contains(&command), "{command:?} does nothing on Windows, and the table says so");
    }
    assert_eq!(only.len(), expected.len(), "no other row is flagged: {only:?}");
    let glass: Vec<Command> = Command::ALL.iter().copied().filter(|command| command.needs_the_glass()).collect();
    assert_eq!(glass, [Command::ToggleGlass, Command::ChangeInterfaceStyle], "the two rows that are seen only where the glass can be worn");
    for command in Command::ALL {
        // Where the glass can be worn, Windows lists every row but the Mac's own.
        assert_eq!(command.listed_with(true, true), !command.only_on_a_mac(), "{command:?}: Windows lists every row but the Mac's own");
        assert_eq!(command.listed_when(false), !command.stands_in_for_the_menu(), "{command:?}: a Mac's palette is the list it was");
        assert!(!(command.only_on_a_mac() && command.stands_in_for_the_menu()), "{command:?}: a row is a Mac's own or a stand-in for its menu, not both");
        assert!(!(command.only_on_a_mac() && command.needs_the_glass()), "{command:?}: a row is a Mac's own or needs the glass, not both");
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
    // Mended again to the NEW fact (b2336): the quiet while a Focus is on is a Mac's alone as well (it asks the Mac's Focus, and Windows has no row for it), so its switch is
    // the second that Windows leaves out, and the list that Windows keeps is two switches shorter than a Mac's.
    // Mended again to the NEW fact (b3498): the colour space of a window's layer (`Use Display P3`) is a Mac's alone as well (`MAC_SWITCHES`), so it is the third that Windows leaves out
    // and the list that Windows keeps is three switches shorter than a Mac's.
    assert_eq!(
        left_out,
        ["auto-secure-input", "display-p3", "told-focus-mute"],
        "the protection of password prompts, the colour space of the layer and the quiet in a Focus are a Mac's alone"
    );
    assert_eq!(windows.len(), mac.len() - 3);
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

/// The two rows of the glass (`Enable translucent window` and `Change interface style...`) do something only where the window can let the desktop through: a Mac, and a Windows
/// from the build that blurs what is behind a window (`theme::glass_supported`). Where it cannot, a pick of the style is kept and nothing is seen (the window says `asked for,
/// which this build cannot show`), so the palette does not offer the rows; where it can, the rows are the same as on a Mac. They were left out of every Windows, with the four
/// rows that only a Mac can do, after Windows could wear the glass and the row of the style in Settings came to it (`build213`).
#[test]
fn the_palette_of_windows_counts_the_two_rows_of_the_glass_only_where_the_window_can_wear_it() {
    let rows = |glass: bool| Command::ALL.iter().copied().filter(|command| command.listed_with(true, glass)).collect::<Vec<Command>>();
    let (with_glass, without_glass) = (rows(true), rows(false));
    // Mended to the NEW fact (b3544): a Mac's own rows are five now (Quick Look is the fifth), so the two counts are one lower.
    // Mended to the NEW fact (the Quick Terminal): a Mac's own rows are nine now, so the two counts are four lower again.
    // Mended to the NEW fact (`Open macOS permissions`): a Mac's own rows are ten now, so the two counts are one lower again.
    assert_eq!(with_glass.len(), Command::ALL.len() - 10, "a Windows that can wear the glass lists every row but the ten that only a Mac can do");
    assert_eq!(without_glass.len(), Command::ALL.len() - 12, "one that cannot leaves out the two rows of the glass as well");
    for row in [Command::ToggleGlass, Command::ChangeInterfaceStyle] {
        assert!(with_glass.contains(&row), "{row:?} is offered where the glass can be worn");
        assert!(!without_glass.contains(&row), "{row:?} is not offered where it cannot");
    }
    // A Mac's palette and a Linux one do not ask: they are the lists they were, whatever the glass says.
    for command in Command::ALL {
        assert_eq!(command.listed_with(false, false), command.listed_with(false, true), "{command:?}: the list of a system that is not Windows");
        assert_eq!(command.listed_with(false, true), command.listed_when(false), "{command:?}: a Mac's palette is the list it was");
    }
    // What the window asks on Windows is the answer of `theme::glass_supported`.
    for command in Command::ALL {
        assert_eq!(command.listed_when(true), command.listed_with(true, crate::theme::glass_supported()), "{command:?}");
    }
}
