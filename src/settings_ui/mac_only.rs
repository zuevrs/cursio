//! The settings that only a Mac can keep (`build177_win_keys_fonts_and_look`, t6): the keys
//! that work from any app (Quick Entry's, and since `build199_win_one_row_native`, p4-2, the keys that show the window, answer the agents, point at the
//! screen and go to the agent that waits), the menu bar icon and the click on it, and dictation (the Mac's own recogniser hears the words,
//! `speech.rs`; its page, with its key, its mode and its language, was drawn on a PC until this line took its place). (The glass look was on this list until Windows could show the desktop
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
//! This file takes nothing from the window, so that what it says is tested wherever the program is built.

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
    /// `Click on the menu bar icon`: the icon is the Mac's menu bar, and Windows has none.
    MenuBarClick,
    /// `Answer agents`: the key that opens the agent that waits most, from any app.
    AgentsKey,
    /// `Point at the screen`: the key that draws a frame over the screen, from any app (the picture is taken by the Mac's own tool).
    RegionKey,
    /// `Next agent that waits`: the key that goes to the next agent that waits, from any app.
    NextWaitingKey,
    /// The page `Dictation`: the words are heard by the Mac's own recogniser (`speech.rs`), and no other system has one here.
    Dictation,
    /// `Menu bar icon`: the icon that the app puts in the Mac's menu bar, which Windows does not have.
    MenuBarIcon,
}

impl MacOnly {
    /// Every one of them, in the order of the pages that hold them: the list that the tests walk.
    #[cfg(test)]
    pub(super) const ALL: [MacOnly; 8] = [
        MacOnly::SummonKey,
        MacOnly::QuickEntryKey,
        MacOnly::MenuBarClick,
        MacOnly::AgentsKey,
        MacOnly::RegionKey,
        MacOnly::NextWaitingKey,
        MacOnly::Dictation,
        MacOnly::MenuBarIcon,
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
        }
    }

    /// What stands where its control does, on a system that is `windows` or is not: the one line on Windows, and nothing (the control as it was)
    /// anywhere else. The system is a parameter so that one test says both.
    pub(super) const fn line(self, windows: bool) -> Option<&'static str> {
        if windows { Some(NOT_ON_WINDOWS) } else { None }
    }
}

/// The switches of the Terminal and Notifications pages that only a Mac has and that the palette would make a command of (`switches::facts`): the
/// protection of password prompts (the lock that the Mac's keyboard layer keeps) and the number on the Dock icon. On Windows the palette makes no
/// `Enable` or `Disable` for them. The third lock, `secure-keyboard-entry`, has a command of its own, which carries the flag of the command table
/// (`palette::Command::only_on_a_mac`); a test holds the two to each other.
const MAC_SWITCHES: [&str; 2] = ["auto-secure-input", "dock-badge"];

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
        // cards on Windows too. So the list is eight and not eleven.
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
                "Menu bar icon"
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
    fn the_switches_that_only_a_mac_has_are_these_and_the_dock_badge_is_the_one_of_the_nine() {
        assert_eq!(MAC_SWITCHES, ["auto-secure-input", "dock-badge"]);
        assert!(switch_is_a_macs(MacOnly::DockBadge.word()), "the switch of the Dock badge is named as its line is");
        for id in ["visual-bell", "secure-keyboard-entry", "notifications", ""] {
            assert!(!switch_is_a_macs(id), "{id}: not in the list (the lock of the keyboard has a command of its own, which the table of the palette flags)");
        }
    }
}
