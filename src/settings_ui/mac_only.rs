//! The settings that only a Mac can keep (`build177_win_keys_fonts_and_look`, t6): the keys
//! that work from any app (Quick Entry's, and since `build199_win_one_row_native`, p4-2, the keys that show the window, answer the agents, point at the
//! screen and go to the agent that waits), the menu bar icon and the click on it, dictation (the Mac's own recogniser hears the words,
//! `speech.rs`; its page, with its key, its mode and its language, was drawn on a PC until this line took its place), and Secure Keyboard Entry with the form of it
//! that comes on at a password prompt (the call that keeps other programs from reading the keys is the Mac's, `secure_input.rs`). (The glass look was on this list until Windows could show the desktop
//! through its window too, `build213`: its row is the same on both, and says why when a computer cannot.) On Windows a control for one of them does
//! nothing, and a control that does nothing is worse than none. The row keeps its title and the words under it, so that the search still finds it and
//! says what it is, and shows one quiet line where the control stood. On a Mac and on Linux the rows are as they were.
//!
//! The number on the Dock icon, and what it counts, were in this list until `build209_win_notifications_taskbar` (n5): on Windows the same number is
//! laid over the button of the window on the taskbar (`os_taskbar`), so its two rows do what they say there and have their controls, as on a Mac.
//!
//! The Dock icon's bounce is not in the list: it has no setting. `notify` does it by itself, by the Mac's own call; on Windows the taskbar button flashes
//! for the same asks (`Shell::flash_if_asked`), and that has no setting either.
//!
//! Four of the ten do not show the line any more (`build208_win_words_and_dead_rows`, w1): the menu bar icon and the click on it, and Secure Keyboard Entry with
//! the form of it at a password prompt (they were given the line first, by t7 of `build218_win_thread_comes_up`, and w1's decision to hide them is the one that
//! stands). All four rows are hidden on Windows (`ABSENT`): the icon is not there, nor is the lock on what is typed, so a row for either, or for what a click
//! on the icon does, would stand for nothing, and be found by a search for `menu bar` or `secure keyboard`.
//!
//! This file takes nothing from the window but the names of the pages and the items of one, so that what it says is tested wherever the program is
//! built. The rows that Windows does not have at all (`ABSENT`) are in it too: a row whose whole point is a Mac's own thing, which a Windows page does
//! not draw and its search is not given.

use super::{Item, Page};
use std::sync::atomic::{AtomicBool, Ordering};

/// The one line that stands where the control of such a setting would, the same for each of them.
pub(super) const NOT_ON_WINDOWS: &str = "Not available on Windows";

/// A setting whose control does nothing where the system is Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MacOnly {
    /// `Quick Entry`: the key that opens the bar over every app.
    QuickEntryKey,
    /// `Show Cursio`: the key that brings the window to the front from any app (`hotkey.rs` registers it with the Mac's own call, and only there).
    SummonKey,
    /// `Click on the menu bar icon`: the icon is the Mac's menu bar, and Windows has none. Its row is not drawn on Windows at all (`ABSENT`).
    MenuBarClick,
    /// `Answer agents`: the key that opens the agent that waits most, from any app.
    AgentsKey,
    /// `Point at the screen`: the key that draws a frame over the screen, from any app (the picture is taken by the Mac's own tool).
    RegionKey,
    /// `Next agent that waits`: the key that goes to the next agent that waits, from any app.
    NextWaitingKey,
    /// The page `Dictation`: the words are heard by the Mac's own recogniser (`speech.rs`), and no other system has one here.
    Dictation,
    /// `Menu bar icon`: the icon that the app puts in the Mac's menu bar, which Windows does not have. Its row is not drawn on Windows at all (`ABSENT`).
    MenuBarIcon,
    /// `Secure Keyboard Entry`: the Mac's own call that keeps other programs from reading what is typed (`secure_input.rs`); nothing on Windows is asked for it.
    /// Its row is not drawn on Windows at all (`ABSENT`).
    SecureKeyboardEntry,
    /// `Protect password prompts`: puts that call on while a password is asked for, and has nothing to put on where the call is not there.
    /// Its row is not drawn on Windows at all (`ABSENT`).
    PasswordPrompts,
}

impl MacOnly {
    /// Every one of them, in the order of the pages that hold them: the list that the tests walk.
    #[cfg(test)]
    pub(super) const ALL: [MacOnly; 10] = [
        MacOnly::SummonKey,
        MacOnly::QuickEntryKey,
        MacOnly::MenuBarClick,
        MacOnly::AgentsKey,
        MacOnly::RegionKey,
        MacOnly::NextWaitingKey,
        MacOnly::Dictation,
        MacOnly::MenuBarIcon,
        MacOnly::SecureKeyboardEntry,
        MacOnly::PasswordPrompts,
    ];

    /// The title of its row, as the page says it and as the search is matched against it.
    pub(super) const fn title(self) -> &'static str {
        match self {
            MacOnly::QuickEntryKey => "Quick Entry",
            MacOnly::SummonKey => "Show Cursio",
            MacOnly::MenuBarClick => "Click on the menu bar icon",
            MacOnly::AgentsKey => "Answer agents",
            MacOnly::RegionKey => "Point at the screen",
            MacOnly::NextWaitingKey => "Next agent that waits",
            MacOnly::Dictation => "Dictation",
            MacOnly::MenuBarIcon => "Menu bar icon",
            MacOnly::SecureKeyboardEntry => "Secure Keyboard Entry",
            MacOnly::PasswordPrompts => "Protect password prompts",
        }
    }

    /// The word that names its line to a script that looks at the window.
    pub(super) const fn word(self) -> &'static str {
        match self {
            MacOnly::QuickEntryKey => "quick-entry",
            MacOnly::SummonKey => "summon",
            MacOnly::MenuBarClick => "menu-bar-click",
            MacOnly::AgentsKey => "agents-key",
            MacOnly::RegionKey => "region-key",
            MacOnly::NextWaitingKey => "next-waiting",
            MacOnly::Dictation => "dictation",
            MacOnly::MenuBarIcon => "menu-bar-icon",
            MacOnly::SecureKeyboardEntry => "secure-keyboard-entry",
            MacOnly::PasswordPrompts => "password-prompts",
        }
    }

    /// What stands where its control does, on a system that is `windows` or is not: the one line on Windows, and nothing (the control as it was)
    /// anywhere else. The system is a parameter so that one test says both.
    pub(super) const fn line(self, windows: bool) -> Option<&'static str> {
        if windows { Some(NOT_ON_WINDOWS) } else { None }
    }
}

/// The rows that a window of Windows does not draw at all, and that its search is not given (`build208_win_words_and_dead_rows`, w1): switches whose whole
/// point is a Mac's own thing: the lock that the Mac's keyboard layer keeps on what is typed (two rows of the Terminal page), the icon of the Mac's menu bar
/// and what a click on it does; and the login item (`Open Cursio at login`), which the Mac keeps in its System Settings and which Windows has no call for
/// (the row stood greyed with `Available when Cursio is in Applications`, a Mac's folder). A control for one of them changes nothing on Windows. The rows
/// above keep their title and show the one line, which says what the setting is to a person who looks for it; these are hidden, so that what a person
/// looks for on Windows (`menu bar`, `login item`, `secure input`) is not found in a row that is not there. Each is `(the page, the title of the row)`,
/// the title as the page says it.
const ABSENT: [(Page, &str); 7] = [
    (Page::Terminal, "Secure Keyboard Entry"),
    (Page::Terminal, "Protect password prompts"),
    (Page::General, MacOnly::MenuBarIcon.title()),
    (Page::Shortcuts, MacOnly::MenuBarClick.title()),
    (Page::General, "Open Cursio at login"),
    // The keys of the rail's tiles are registered with the Mac's own call, like the keys above that work from any app; on Windows there is none to switch.
    (Page::Rail, "Keys for the tiles"),
    // The soft tap on the trackpad is the Mac's own call too (`NSHapticFeedbackManager`); a Windows page has nothing to tap with.
    (Page::Rail, "Taps for the pull"),
];

/// Whether the row titled `title` on `page` is one that a window of Windows (`windows`) has not, and so does not draw or look through.
pub(super) fn absent_on(windows: bool, page: Page, title: &str) -> bool {
    windows && ABSENT.iter().any(|(there, named)| *there == page && *named == title)
}

/// The items of a page as a window has them: all of them anywhere but on Windows, and there without the rows of `ABSENT` (in a group of advanced settings
/// too). The system is a parameter so that one test says both.
pub(super) fn left_out(windows: bool, page: Page, items: Vec<Item>) -> Vec<Item> {
    if !windows {
        return items;
    }
    items
        .into_iter()
        .filter_map(|item| match item {
            Item::Row(ref row) | Item::Pointer(ref row) if absent_on(true, page, row.title) => None,
            Item::Advanced(mut group) => {
                group.items = left_out(true, page, std::mem::take(&mut group.items));
                Some(Item::Advanced(group))
            }
            other => Some(other),
        })
        .collect()
}

/// The switches of the Terminal page that only a Mac has and that the palette would make a command of (`switches::facts`): the protection of password
/// prompts (the lock that the Mac's keyboard layer keeps). On Windows the palette makes no `Enable` or `Disable` for it. The other lock,
/// `secure-keyboard-entry`, has a command of its own, which carries the flag of the command table (`palette::Command::only_on_a_mac`); a test holds the
/// two to each other. The switch of the Dock badge is not here: since `build209_win_notifications_taskbar` (n5, n6) the number is laid over the button of
/// the window on the taskbar, so on Windows the switch changes what the window does, and the palette makes its command there as on a Mac.
const MAC_SWITCHES: [&str; 1] = ["auto-secure-input"];

/// Whether the switch called `id` is one that only a Mac has: the palette makes no command of it on Windows.
pub(super) fn switch_is_a_macs(id: &str) -> bool {
    MAC_SWITCHES.contains(&id)
}

/// Whether a test has the pages drawn as Windows draws them.
static PRETEND: AtomicBool = AtomicBool::new(false);

/// Whether the system is Windows, as the pages ask it. A test draws the pages as a Mac does whatever system runs it (the tests of a window are the Mac's on every system,
/// as with `keymap::windows::windows_keys`), and a test that wants the pages of Windows says so with `pretend_windows`; nothing else can.
pub(super) fn windows_here() -> bool {
    if cfg!(test) { PRETEND.load(Ordering::Relaxed) } else { cfg!(windows) }
}

/// Whether the pages leave out the rows of `ABSENT`: they do where they are drawn as Windows draws them.
pub(super) fn hides_rows() -> bool {
    windows_here() && !shown_anyway()
}

/// Whether a test asks for the rows of `ABSENT` on a Windows page too, as the pages were before they were left out: only the list of rows that is kept to
/// compare with (`window_tests::rows_dump`) does, and it holds the window while it is set.
#[cfg(all(test, feature = "offscreen"))]
static SHOW_ABSENT: AtomicBool = AtomicBool::new(false);

#[cfg(all(test, feature = "offscreen"))]
fn shown_anyway() -> bool {
    SHOW_ABSENT.load(Ordering::Relaxed)
}

#[cfg(not(all(test, feature = "offscreen")))]
fn shown_anyway() -> bool {
    false
}

#[cfg(all(test, feature = "offscreen"))]
pub(super) fn show_absent(on: bool) {
    SHOW_ABSENT.store(on, Ordering::Relaxed);
}

/// Has the pages of a window test drawn as Windows draws them. The window tests of one run share the one flag, so a test that sets it holds the
/// window (`lock_window`) while it is set and puts it back to off.
#[cfg(all(test, feature = "offscreen"))]
pub(super) fn pretend_windows(on: bool) {
    PRETEND.store(on, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_that_only_a_mac_keeps_are_these_and_each_shows_the_one_line_on_windows_and_its_control_anywhere_else() {
        let titles = MacOnly::ALL.map(MacOnly::title);
        // Mended to the NEW fact (build209, n6): `Dock badge` and `Dock badge counts` are not on this list now. The number is laid over the button of the window on
        // the taskbar on Windows (`os_taskbar`), so those two rows have their controls there. `Interface style` is not on it either since `build213`: its row has its
        // cards on Windows too. So the list was eight and not eleven; it is ten with the last two, the rows of the Terminal page that keep other programs from reading
        // the keys (`build218_win_thread_comes_up`, t7), which a Windows page does not draw at all (`ABSENT`) but whose titles the page and the list say once.
        assert_eq!(
            titles,
            [
                "Show Cursio",
                "Quick Entry",
                "Click on the menu bar icon",
                "Answer agents",
                "Point at the screen",
                "Next agent that waits",
                "Dictation",
                "Menu bar icon",
                "Secure Keyboard Entry",
                "Protect password prompts"
            ]
        );
        for (at, title) in titles.iter().enumerate() {
            assert!(!titles[..at].contains(title), "{title} is listed twice");
        }
        let words = MacOnly::ALL.map(MacOnly::word);
        for (at, word) in words.iter().enumerate() {
            assert!(!words[..at].contains(word), "{word} names two lines");
        }
        assert_eq!(NOT_ON_WINDOWS, "Not available on Windows");
        for setting in MacOnly::ALL {
            assert_eq!(setting.line(true), Some("Not available on Windows"), "{setting:?} on Windows shows the line, not a control that does nothing");
            assert_eq!(setting.line(false), None, "{setting:?} on a Mac, and on Linux, shows its control as it was");
        }
    }

    #[test]
    fn the_rows_that_windows_has_not_are_these_and_each_is_hidden_by_its_page_and_title_alone() {
        assert_eq!(
            ABSENT.map(|(page, title)| (page.title(), title)),
            [
                ("Terminal", "Secure Keyboard Entry"),
                ("Terminal", "Protect password prompts"),
                // Mended to the new fact (build242, item 3): the menu bar icon and the login item are rows of General, the page that stands first.
                ("General", "Menu bar icon"),
                ("Keyboard", "Click on the menu bar icon"),
                ("General", "Open Cursio at login"),
                // Mended to the new fact (build274, the keys of the tiles): Ctrl-Opt-1 to 9 are a Mac's own call, so their row on the Rail page is hidden on Windows.
                ("Rail", "Keys for the tiles"),
                // Mended to the new fact (build275, the pull of the rail): the taps for the pull are the Mac's own call, so their row is hidden on Windows too.
                ("Rail", "Taps for the pull"),
            ]
        );
        assert_eq!(ABSENT[0].1, MacOnly::SecureKeyboardEntry.title(), "Secure Keyboard Entry is one of the ten too, and is named as they are");
        assert_eq!(ABSENT[1].1, MacOnly::PasswordPrompts.title(), "Protect password prompts is one of the ten, and is named as they are");
        assert_eq!(ABSENT[2].1, MacOnly::MenuBarIcon.title(), "the menu bar icon is one of the ten too, and is named as they are");
        assert_eq!(ABSENT[3].1, MacOnly::MenuBarClick.title(), "the click on the menu bar icon is one of the ten, and is named as they are");
        for (page, title) in ABSENT {
            assert!(absent_on(true, page, title), "{title} is hidden on Windows");
            assert!(!absent_on(false, page, title), "{title} is drawn on a Mac and on Linux");
            assert!(!absent_on(true, page, "Visual bell"), "a row that is not in the list is drawn");
        }
    }

    #[test]
    fn the_switch_that_only_a_mac_has_is_this_and_the_dock_badge_is_not_one_of_them() {
        // Mended to the NEW fact (build209, n5 and n6): the Dock badge has its controls on Windows, where the number is laid over the button on the taskbar, so its
        // switch is made a command there too and is no longer in the list (it was the second of two).
        assert_eq!(MAC_SWITCHES, ["auto-secure-input"]);
        assert!(switch_is_a_macs("auto-secure-input"), "the protection of password prompts is a Mac's alone");
        for id in ["visual-bell", "secure-keyboard-entry", "notifications", "dock-badge", ""] {
            assert!(!switch_is_a_macs(id), "{id}: not in the list (the lock of the keyboard has a command of its own, which the table of the palette flags)");
        }
    }
}
