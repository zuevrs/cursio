//! The settings that only a Mac can keep (`build177_win_keys_fonts_and_look`, t6): the keys
//! that work from any app (Quick Entry's, and since `build199_win_one_row_native`, p4-2, the key that points at the screen), the click on the menu bar icon,
//! dictation (the Mac's own recogniser hears the words,
//! `speech.rs`; its page, with its key, its mode and its language, was drawn on a PC until this line took its place, and is drawn on a PC again since a spoken conversation hears with the
//! recognizers of Windows: `pc_voice`, with the three rows that only typed dictation reads left out, `ABSENT`), and Secure Keyboard Entry with the form of it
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
//! Three of the six do not show the line any more (`build208_win_words_and_dead_rows`, w1): the click on the menu bar icon, and Secure Keyboard Entry with
//! the form of it at a password prompt (they were given the line first, by t7 of `build218_win_thread_comes_up`, and w1's decision to hide them is the one that
//! stands). All three rows are hidden on Windows (`ABSENT`): the lock on what is typed is not there, and what a click on the icon of the Windows program does is not
//! a choice (a click brings the window, its menu has two items: `tray.rs`), so a row for either would stand for nothing, and be found by a search for
//! `menu bar` or `secure keyboard`.
//!
//! Mended to the new fact (`build300_win_long_tail_window_place`, items 1 to 3 and 5): five rows that were here are not a Mac's alone any more, so they are not in the list
//! and the pages draw their controls on Windows as on a Mac. `Show Cursio`, `Answer agents`, `Next waiting agent` and `Quick Entry` (the key of the small bar over every
//! window, `shell/quick.rs`) are keys that Windows holds for the
//! program from any app (`hotkey/pc.rs` and `hotkey/win32.rs`; a key that another program holds is told in words on the page of the keys, `shell/place.rs`);
//! the row of the icon (`Menu bar icon` on a Mac, `Tray icon` on a PC) is the icon of the program in the notification area (`tray.rs`); and `Open Cursio at login`
//! is a value of the person's own `Run` key (`login_item/run.rs`), written only from the switch of that row.
//!
//! This file takes nothing from the window but the names of the pages and the items of one (and the title of the sheet that takes Cursio off a Mac, which `leave.rs` keeps), so that what it says is tested wherever the program is
//! built. The rows that Windows does not have at all (`ABSENT`) are in it too: a row whose whole point is a Mac's own thing, which a Windows page does
//! not draw and its search is not given.

use super::{Item, Page};
use std::sync::atomic::{AtomicBool, Ordering};

/// The one line that stands where the control of such a setting would, the same for each of them.
pub(super) const NOT_ON_WINDOWS: &str = tr_const!("Not available on Windows");

/// A setting whose control does nothing where the system is Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MacOnly {
    /// `Menu bar click`: what a click on the icon of the Mac's menu bar does; the icon of Windows has one click (it brings the window). Its row is not drawn
    /// on Windows at all (`ABSENT`).
    MenuBarClick,
    /// `Point at screen`: the key that draws a frame over the screen, from any app (the picture is taken by the Mac's own tool).
    RegionKey,
    /// `Secure Keyboard Entry`: the Mac's own call that keeps other programs from reading what is typed (`secure_input.rs`), always or while a password is asked for; nothing on Windows is
    /// asked for it. Its row is not drawn on Windows at all (`ABSENT`).
    SecureKeyboardEntry,
}

impl MacOnly {
    /// Every one of them, in the order of the pages that hold them: the list that the tests walk.
    #[cfg(test)]
    pub(super) const ALL: [MacOnly; 3] = [MacOnly::MenuBarClick, MacOnly::RegionKey, MacOnly::SecureKeyboardEntry];

    /// The title of its row, as the page says it and as the search is matched against it.
    pub(super) fn title(self) -> &'static str {
        match self {
            MacOnly::MenuBarClick => tr!("Menu bar click"),
            MacOnly::RegionKey => tr!("Point at screen"),
            MacOnly::SecureKeyboardEntry => tr!("Secure Keyboard Entry"),
        }
    }

    /// The word that names its line to a script that looks at the window.
    pub(super) const fn word(self) -> &'static str {
        match self {
            MacOnly::MenuBarClick => "menu-bar-click",
            MacOnly::RegionKey => "region-key",
            MacOnly::SecureKeyboardEntry => "secure-keyboard-entry",
        }
    }

    /// What stands where its control does, on a system that is `windows` or is not: the one line on Windows, and nothing (the control as it was)
    /// anywhere else. The system is a parameter so that one test says both.
    pub(super) fn line(self, windows: bool) -> Option<&'static str> {
        if windows { Some(tr!(NOT_ON_WINDOWS)) } else { None }
    }
}

/// The rows that a window of Windows does not draw at all, and that its search is not given (`build208_win_words_and_dead_rows`, w1): switches whose whole
/// point is a Mac's own thing: the lock that the Mac's keyboard layer keeps on what is typed (one row of the Terminal page), and what a click on the icon of the
/// Mac's menu bar does. A control for one of them changes nothing on Windows. The rows above keep their title and show the one line, which says what the setting is
/// to a person who looks for it; these are hidden, so that what a person looks for on Windows (`menu bar click`, `secure input`) is not found in a row that is not
/// there. Each is `(the page, the title of the row)`, the title as the page says it. (The icon itself and the login item were here until
/// `build300_win_long_tail_window_place`: Windows has both now, `tray.rs` and `login_item/run.rs`.)
const ABSENT: [(Page, &str); 24] = [
    (Page::Terminal, tr_const!("Secure Keyboard Entry")),
    // The colour space of a window's layer is the Mac's own (`macos::set_display_p3`); a Windows window has no such choice to make (b3498).
    (Page::Terminal, tr_const!("Use Display P3")),
    (Page::Shortcuts, tr_const!("Menu bar click")),
    // The keys of the rail's tiles are registered with the Mac's own call, like the keys above that work from any app; on Windows there is none to switch.
    (Page::Rail, tr_const!("Tile keys")),
    // The soft tap on the trackpad is the Mac's own call too (`NSHapticFeedbackManager`); a Windows page has nothing to tap with.
    (Page::Rail, tr_const!("Trackpad taps")),
    // The Focus that the tone keeps quiet in is the Mac's own (`INFocusStatusCenter`, `macos::focus_is_on`); Windows has no answer to give.
    (Page::Notifications, tr_const!("Mute in Focus")),
    // Whether the window opens when Cursio starts is kept on a Mac only (b3493): where a PC has no icon that always brings the window back, so it always opens it (`shell/launch.rs`).
    (Page::General, tr_const!("Window on launch")),
    // The layer of glass under each pane is a view of the Mac's own system (`macos::place_pane_glass`); Windows has one backdrop for the whole window and none for a pane.
    (Page::Appearance, tr_const!("Pane glass")),
    // The Dock is the Mac's: the artwork of the icon that stands in it (`dock_icon.rs`) has nothing to set on Windows, whose icon is the one of the program.
    (Page::General, tr_const!("App icon artwork")),
    // The fence is the Mac's own profile of `sandbox-exec` (`fence.rs`); a Windows computer starts every agent as it always did, so a switch there would change nothing.
    (Page::Agents, tr_const!("Fence agents")),
    // The Quick Terminal is a panel of the Mac's own kind (`quick_terminal.rs`: a window of the system that floats over every app and over a full-screen one); a Windows window has none,
    // so its switch and the rows under it (`quick_terminal_rows.rs`) are not drawn there and the search is not given them.
    (Page::Shortcuts, tr_const!("Quick terminal")),
    (Page::Shortcuts, tr_const!("Show quick terminal")),
    (Page::Shortcuts, tr_const!("Opens on")),
    (Page::Shortcuts, tr_const!("Pinned to")),
    (Page::Shortcuts, tr_const!("Width")),
    (Page::Shortcuts, tr_const!("Height")),
    (Page::Shortcuts, tr_const!("Hide when unfocused")),
    (Page::Shortcuts, tr_const!("Hide from sharing")),
    // Typed dictation is the Mac's alone: no recognizer of Windows is given to it (`pc_voice`), so the Return that is pressed after typed words and the words that press it have nothing to set there.
    // Nor has the key: a PC holds four keys of the program from any app and none that talks (`hotkey::holds_the_talk_key`, `shell/place.rs`), so a key set for dictation, on its page and by the way to it
    // from the page of the keys, would be a control that does nothing, and how it is held is not a choice either. A conversation of a Thread is talked in by the button of its strip there.
    (Page::Dictation, tr_const!("Key mode")),
    (Page::Dictation, tr_const!("Send with Return")),
    (Page::Dictation, tr_const!("Words that send")),
    // The strip over a Thread's field that offers the second try at a failed talk is typed dictation's too, so its switch has nothing to set on a PC.
    (Page::Dictation, tr_const!("Retry failed dictation")),
    (Page::Dictation, tr_const!("Dictation key")),
    (Page::Shortcuts, tr_const!("Dictation key")),
];

/// Whether the row titled `title` on `page` is one that a window of Windows (`windows`) has not, and so does not draw or look through. A title that the page asks for through `tr!` is
/// the one of the window's language (`Stay quiet in a Focus`), so it is told by its English and by its words in that language.
pub(super) fn absent_on(windows: bool, page: Page, title: &str) -> bool {
    windows && ABSENT.iter().any(|(there, named)| *there == page && (*named == title || crate::i18n::text(named) == title))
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

/// The switches that only a Mac has and that the palette would make a command of (`switches::facts`): the protection of password prompts on the Terminal page
/// (the lock that the Mac's keyboard layer keeps), and the quiet while a Focus is on, on the Notifications page (b2336: it asks the Mac's Focus, which Windows has
/// no word for), and the matching of the window's colours as Display P3 or sRGB (b3498: the colour space of a Mac's layer). On Windows the palette makes no `Enable` or `Disable` for any of them. The other lock,
/// `secure-keyboard-entry`, has a command of its own, which carries the flag of the command table (`palette::Command::only_on_a_mac`); a test holds the
/// two to each other. The switch of the Dock badge is not here: since `build209_win_notifications_taskbar` (n5, n6) the number is laid over the button of
/// the window on the taskbar, so on Windows the switch changes what the window does, and the palette makes its command there as on a Mac.
const MAC_SWITCHES: [&str; 3] = ["auto-secure-input", "told-focus-mute", "display-p3"];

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
        // Mended to the NEW fact (build300, items 1 to 3): `Show Cursio`, `Answer agents`, `Next waiting agent` and `Menu bar icon` are not on this list now. A PC holds
        // the three keys for the program from any app and has the icon of the program in the notification area, so those rows have their controls there; it is six. And
        // (item 5) `Quick Entry` is not on it either: a PC holds the key of the small bar too, so it is five.
        // Mended to the NEW fact: the two rows of the Terminal page that keep other programs from reading the keys are one row (`Secure Keyboard Entry`, a choice of Off, Passwords or Always), so the
        // list is four and not five; the title `Protect password prompts` is no row any more.
        // Mended to the NEW fact (his A1492): `Dictation` is not on it either. A Windows PC hears a spoken conversation (`pc_voice`), so its page has its rows there, and the three that only typed dictation reads are in `ABSENT`; the list is three.
        assert_eq!(titles, ["Menu bar click", "Point at screen", "Secure Keyboard Entry"]);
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
    fn each_row_that_windows_has_not_is_hidden_by_its_page_and_title_alone() {
        assert_eq!(ABSENT[0].1, MacOnly::SecureKeyboardEntry.title(), "Secure Keyboard Entry is one of the six too, and is named as they are");
        // Mended to the NEW fact: the row `Protect password prompts` is a choice of the row above it, so the click on the menu bar icon is the third of the list and not the fourth.
        assert_eq!(ABSENT[2].1, MacOnly::MenuBarClick.title(), "the click on the menu bar icon is one of the six, and is named as they are");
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
        // Mended to the NEW fact (b2336, his A994): the switch of the Focus is a Mac's alone too, so it is the second of two again.
        // Mended to the NEW fact (b3498): the switch `Use Display P3` is a Mac's alone too (the colour space of a layer), so it is the third of three.
        assert_eq!(MAC_SWITCHES, ["auto-secure-input", "told-focus-mute", "display-p3"]);
        assert!(switch_is_a_macs("auto-secure-input"), "the protection of password prompts is a Mac's alone");
        assert!(switch_is_a_macs("told-focus-mute"), "the Focus is a Mac's alone");
        for id in ["visual-bell", "secure-keyboard-entry", "notifications", "dock-badge", ""] {
            assert!(!switch_is_a_macs(id), "{id}: not in the list (the lock of the keyboard has a command of its own, which the table of the palette flags)");
        }
    }
}
