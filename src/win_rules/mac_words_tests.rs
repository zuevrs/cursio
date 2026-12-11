//! A Windows window names no Mac (`build208_win_words_and_dead_rows`, w6). Three screens are made from a table that a test can read without a picture: the help text
//! (`help_as`), the palette (the command table, `Command::ALL`, with the setup rows and the switch rows), and the rows of the Settings pages (`SettingsView::searchable_of`,
//! read in `settings_ui/window_tests/mac_words.rs`, where the window is). Each is read as Windows says it, and a line that names a Mac, in the words that a person reads, is a
//! mistake unless a table here gives a reason for the row. Like the tables of `tests.rs` they only shrink: a row that is in one and no longer names a Mac fails the test and says
//! so, and a row that names a Mac and is in none fails it and says what to paste.
//!
//! What names a Mac is the Mac itself and the places that only it has: Dock, menu bar, Finder, Spotlight, System Settings, macOS. The keys that a Mac calls Option and Command
//! are the words of the key map (`keymap::windows`, `keymap::live`) and have their own lint (`MAC_KEYS`, in `tests.rs`): they are not read here.

pub(crate) use crate::testkit::mac_words::names_the_mac;

/// What is wrong with a screen: each line of `said` (the place that it is a row of, and what the row says there) that names a Mac and whose place is not in `stays`, as a row
/// that can be pasted into the table; and each place of `stays` that says no Mac now, or has no reason. A place is said once, whatever number of its lines name a Mac.
pub(crate) fn mistakes(said: &[(String, String)], stays: &[(&str, &str)]) -> Vec<String> {
    let mut wrong = Vec::new();
    let mut named: Vec<&str> = Vec::new();
    for (place, line) in said {
        if let Some(word) = names_the_mac(line)
            && !named.contains(&place.as_str())
        {
            named.push(place);
            if !stays.iter().any(|(stays, _)| stays == place) {
                wrong.push(format!("    ({place:?}, \"why it stays\"), // `{line}` says {word}"));
            }
        }
    }
    for (place, why) in stays {
        if !named.contains(place) {
            wrong.push(format!("`{place}` is in the table and names no Mac now (or is not a row any more): take it out"));
        }
        if why.trim().is_empty() {
            wrong.push(format!("`{place}` is in the table with no reason"));
        }
    }
    wrong
}

/// Lines of the help of Windows that name a Mac, each as it stands (trimmed), and why it stays.
const HELP_STAYS: &[(&str, &str)] = &[];

/// Rows of the palette of Windows that name a Mac: the command as `Command` names it, a setup row as `setup TITLE` and a switch as `switch ID`; and why it stays.
#[cfg(feature = "gui")]
const PALETTE_STAYS: &[(&str, &str)] = &[
    (
        "switch dock-badge",
        "the switch of the row `Dock badge` of the Notifications page, which Windows keeps under that name (`SETTINGS_STAYS`): `build209_win_notifications_taskbar` lays the number over the taskbar button, so Enable and Disable are offered there as on a Mac",
    ),
    // The palette of Windows lists `Dock pane`, the title of `ReturnPaneToSplit`: its word is the verb of putting a floating pane back into its split, and names no Mac.
    (
        "ReturnPaneToSplit",
        "`Dock pane` puts a floating pane back into its split: dock is the verb for that on every system, and no Mac's Dock is meant",
    ),
];

/// Rows of the Settings of Windows that name a Mac: `PAGE: TITLE`, the title as Windows says it; and why it stays.
#[cfg(feature = "offscreen")]
pub(crate) const SETTINGS_STAYS: &[(&str, &str)] = &[
    // Mended to the NEW fact (build209, n5 and n6): this row is no longer one of the nine that say `Not available on Windows`. On Windows the number is laid over the
    // button of the window on the taskbar, so it has its control there; the title stays the name of the setting (`dock_badge`), and the words under it
    // already say the icon of the app (`os_words`). The row that stood beside it, `Dock badge counts`, is gone (pack_settings_same_thing_twice_1129).
    (
        "Notifications: Dock badge",
        "the row has its control on Windows (`build209_win_notifications_taskbar`: the number is laid over the button on the taskbar) and keeps the name of its setting, `dock_badge`; the words under it say the icon of the app",
    ),
    // Mended to the NEW fact (b2449, 9f53aaaf8): the page `Set up this PC` is listed on Windows and is about letting a Mac in, so the Mac is the other computer that its words are about.
    ("Set up this PC: The Mac's key", "the step is about the key that the Mac holds and this PC trusts to let the Mac in over ssh: the Mac is the other computer of the page, not a word of a Mac's own setting"),
    ("Set up this PC: On the Mac", "the step is what is typed on the Mac once this PC is ready (b2449): the Mac is where the person goes next, so the title names it"),
    // Mended to the NEW fact (the calm page: each step has one line of words under its title): two of those lines say the Mac, which is the other computer of the page.
    ("Set up this PC: Where Cursio is", "the line says that the Mac starts Cursio on this PC with the command of the step: the Mac is the other computer of the page, which runs it"),
    ("Set up this PC: OpenSSH Server", "the line says that the firewall lets the Mac in on port 22: the Mac is the other computer of the page, which this step lets in"),
    // Two rows that stood here are not here any more (mended to the NEW facts of `s6`, which is in the floor): `Computers: Name this Mac` is said `Name this PC` on Windows
    // (`page_words::name_this_computer`, `this_computer`), and `Dictation: Recognize on this Mac` is not a row of the Windows page, which has its one line and no other row.
];

#[test]
fn the_words_of_a_mac_are_found_by_what_they_are() {
    for (line, word) in [
        ("the number on the Dock icon", "dock"),
        ("Show in Finder", "finder"),
        ("an icon in the menu bar", "menu bar"),
        ("The Menu Bar", "menu bar"),
        ("what macOS asks", "macos"),
        ("System Settings, Privacy", "system settings"),
        ("this Mac's name", "mac"),
        ("Search with Spotlight", "spotlight"),
    ] {
        assert_eq!(names_the_mac(line), Some(word), "{line}");
    }
    for line in ["Docker and Dockerfile", "a macro", "Alt as Meta", "Show in Explorer", "this_mac_name", "the settings of the system", "the bar and the menu", ""] {
        assert_eq!(names_the_mac(line), None, "{line}");
    }
}

#[test]
fn a_row_that_names_a_mac_is_a_mistake_unless_the_table_has_it_and_a_row_of_the_table_that_names_none_is_one_too() {
    let said: Vec<(String, String)> = [("a", "the Dock"), ("a", "and Finder"), ("b", "fine"), ("c", "Finder"), ("d", "macOS")].map(|(place, line)| (place.to_string(), line.to_string())).to_vec();
    let wrong = mistakes(&said, &[("a", "kept on purpose"), ("b", "was a Mac's"), ("x", "gone"), ("d", " ")]);
    assert_eq!(
        wrong,
        [
            "    (\"c\", \"why it stays\"), // `Finder` says finder".to_string(),
            "`b` is in the table and names no Mac now (or is not a row any more): take it out".to_string(),
            "`x` is in the table and names no Mac now (or is not a row any more): take it out".to_string(),
            "`d` is in the table with no reason".to_string(),
        ]
    );
    assert!(mistakes(&said, &[("a", "x"), ("c", "x"), ("d", "x")]).is_empty());
}

#[test]
fn the_help_of_windows_names_no_mac_but_where_a_reason_is_given() {
    let said: Vec<(String, String)> = crate::help_as(true, "x").lines().map(|line| (line.trim().to_string(), line.to_string())).collect();
    let wrong = mistakes(&said, HELP_STAYS);
    assert!(wrong.is_empty(), "the help of Windows names a Mac: say it another way in `win_help` (PHRASES), or add the line to HELP_STAYS with a reason:\n{}", wrong.join("\n"));
}

#[cfg(feature = "gui")]
#[test]
fn the_palette_of_windows_names_no_mac_but_where_a_reason_is_given() {
    use crate::palette::{Command, Setup};
    let mut said: Vec<(String, String)> = Vec::new();
    for command in Command::ALL.iter().filter(|command| command.listed_when(true)) {
        for line in [Some(command.title()), command.title_while_on(), command.detail()].into_iter().flatten() {
            said.push((format!("{command:?}"), line.to_string()));
        }
    }
    for setup in Setup::ALL {
        for line in [Some(setup.title()), setup.detail()].into_iter().flatten() {
            said.push((format!("setup {}", setup.title()), line.to_string()));
        }
    }
    for fact in crate::settings_ui::switches::facts_as(true, &crate::config::Config::default()) {
        said.push((format!("switch {}", fact.id), fact.title.clone()));
        said.push((format!("switch {}", fact.id), fact.words.clone()));
    }
    let wrong = mistakes(&said, PALETTE_STAYS);
    assert!(wrong.is_empty(), "the palette of Windows names a Mac: leave the row out there (`Command::only_on_a_mac`) or say it another way, or add it to PALETTE_STAYS with a reason:\n{}", wrong.join("\n"));
}
