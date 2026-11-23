//! Where Cursio's icon is, once the row `Show app icon` (`[menubar] icon` and `dock`, `config::ShowAppIcon`) and Over Full-Screen Apps are put together (his A1065a, b3176).
//!
//! Both ask the same thing of the system, the kind of app. The system lets an app come over one that has the whole screen only if the app has no Dock icon (an `Accessory` app), and
//! `Menu bar only` is that very kind chosen on purpose, so the Dock icon is there only where the row wants it and the window is not over full-screen apps. The icon in the menu bar is
//! there where the row wants it, and always where the Dock icon is not: an app with neither is found by nobody, and the menu of that icon (Settings, Quit) is the way back to it.
//!
//! `Menu bar only` takes the Dock icon away only while the window is away (b3492, after Rex Beta: its Dock icon is hidden only while every window is closed). An app without a Dock icon has no
//! menu bar of its own, so a window that is shown while the app is of the menu bar alone would have no File, Edit or View over it: the window brings the Dock icon with it, and the icon goes
//! when the window does (`Shell::show` and `hide`). The drop-down window is a drawer that comes for a moment, so it never counts as shown: with it the Dock icon stays away as it always did.
//!
//! The first half of this file is the rule alone, with no call to the system, so that a test says it with no window; the calls are the shell's (the second half). A PC has no Dock and
//! reads `icon` alone, so the file is a Mac's.

use super::*;
use crate::config::ShowAppIcon;

/// What is on the screen of Cursio's icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Presence {
    /// The icon in the Dock: the app is a regular one. Without it the app is of the menu bar alone.
    pub dock: bool,
    /// The icon in the menu bar.
    pub menu_bar: bool,
}

/// The icons that the row `show` asks for, where the window is over full-screen apps (`over_fullscreen`) or not, and whether the window is on the screen (`shown`): `Menu bar only` has the
/// Dock icon while it is, and only then.
pub(super) fn presence(show: ShowAppIcon, over_fullscreen: bool, shown: bool) -> Presence {
    let dock = !over_fullscreen && (show != ShowAppIcon::MenuBarOnly || shown);
    Presence { dock, menu_bar: show != ShowAppIcon::DockOnly || !dock }
}

/// Whether the Dock icon is another one when the file moves from the word `old` to the word `new`. Only then is the system asked for a kind of app again: that takes the keyboard
/// away from the window, so a change of any other setting, or of the menu bar icon alone, must not ask.
pub(super) fn dock_moved(old: ShowAppIcon, new: ShowAppIcon, over_fullscreen: bool, shown: bool) -> bool {
    presence(old, over_fullscreen, shown).dock != presence(new, over_fullscreen, shown).dock
}

/// The line that the dump for the scripts has of the icons (`Shell::describe`), none while both are there, which is how Cursio has always been.
pub(super) fn describe(presence: Presence) -> Option<&'static str> {
    match (presence.dock, presence.menu_bar) {
        (true, true) => None,
        (true, false) => Some("app icon: Dock only\n"),
        (false, _) => Some("app icon: menu bar only\n"),
    }
}

impl Shell {
    /// Whether the row counts the window as shown: it is on the screen, in the style of the ordinary window. The drop-down one is a drawer, and never counts.
    pub(super) fn window_is_shown(&self) -> bool {
        self.visible && self.style == SummonStyle::Window
    }

    /// Where Cursio's icon is now: what the row says, whether the window is over full-screen apps, and whether the window is shown.
    pub(super) fn presence(&self) -> Presence {
        presence(self.config.menubar.app_icon(), self.over_fullscreen, self.window_is_shown())
    }

    /// The window was shown or sent away (`visible` has just changed from `was_visible`): where that moves the Dock icon, the app's kind is put again, and the number that says that something waits
    /// is put where the icon that is there now can show it (the Dock icon's badge, or the menu bar icon's count). A Mac's: a PC has no Dock.
    pub(super) fn app_kind_follows_the_window(&mut self, was_visible: bool, window: &Window, cx: &mut Context<Self>) {
        if self.scripted {
            return;
        }
        let (show, over) = (self.config.menubar.app_icon(), self.over_fullscreen);
        let before = was_visible && self.style == SummonStyle::Window;
        if presence(show, over, before).dock != presence(show, over, self.window_is_shown()).dock {
            self.put_the_app_kind(cx);
            self.refresh_attention(window, cx);
        }
    }

    /// Puts the app's kind (with a Dock icon, or the menu bar's alone) and the icon in the menu bar as `presence` says: the one step that the row, the switch of Over Full-Screen
    /// Apps and the start of the app all take, so that none of them undoes what another has put (turning Over Full-Screen Apps off does not bring the Dock icon back for an app that
    /// the row has put in the menu bar alone). The icon is made where it is wanted and taken where it is not, and the window stays always at hand while an icon is there.
    pub(super) fn put_the_app_kind(&mut self, cx: &mut Context<Self>) {
        let here = self.presence();
        cx.set_activation_policy(if here.dock { gpui_kit::ActivationPolicy::Regular } else { gpui_kit::ActivationPolicy::Accessory });
        if here.menu_bar {
            if self.status.is_none() {
                self.make_status_item();
            }
        } else {
            self.status = None;
        }
        self.resident = self._registration.is_some() || self.status.is_some();
    }

    /// A change of kind takes the keyboard away, so a window that is on the screen asks for it back.
    pub(super) fn take_the_keyboard_back(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.visible {
            cx.activate(true);
            window.activate_window();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ShowAppIcon::{DockAndMenuBar, DockOnly, MenuBarOnly};

    const WORDS: [ShowAppIcon; 3] = [DockAndMenuBar, DockOnly, MenuBarOnly];

    #[test]
    fn the_icons_are_what_the_row_says_and_over_full_screen_apps_takes_the_dock_one_away() {
        // The row, whether the window is over full-screen apps, and what is there: the Dock icon, the menu bar icon. MENDED (b3492): the window is away in every row, which is the
        // only state that `Menu bar only` ever had before; a window that is shown has its own test below.
        let table = [
            (DockAndMenuBar, false, true, true),
            (DockOnly, false, true, false),
            (MenuBarOnly, false, false, true),
            (DockAndMenuBar, true, false, true),
            (DockOnly, true, false, true),
            (MenuBarOnly, true, false, true),
        ];
        for (show, over, dock, menu_bar) in table {
            assert_eq!(presence(show, over, false), Presence { dock, menu_bar }, "{show:?}, over full-screen apps: {over}");
        }
    }

    #[test]
    fn a_window_that_is_shown_has_the_dock_icon_whatever_the_row_says_except_over_full_screen_apps() {
        for show in WORDS {
            assert!(presence(show, false, true).dock, "{show:?}: the window that is shown has the Dock icon, and with it the menu bar of the app");
            assert!(!presence(show, true, true).dock, "{show:?}: over full-screen apps there is none, shown or not");
        }
        assert_eq!(presence(MenuBarOnly, false, true), Presence { dock: true, menu_bar: true }, "both icons while the window is there, and the menu bar one stays when it goes");
        assert_eq!(presence(DockAndMenuBar, false, true), presence(DockAndMenuBar, false, false), "the other two words do not follow the window");
        assert_eq!(presence(DockOnly, false, true), presence(DockOnly, false, false));
    }

    #[test]
    fn cursio_is_never_left_with_no_icon_at_all() {
        for show in WORDS {
            for over in [false, true] {
                for shown in [false, true] {
                    let here = presence(show, over, shown);
                    assert!(here.dock || here.menu_bar, "{show:?}, over full-screen apps: {over}, window shown: {shown}");
                }
            }
        }
    }

    #[test]
    fn the_system_is_asked_for_a_kind_of_app_only_when_the_dock_icon_moves() {
        // MENDED (b3492): with the window away, which is where `Menu bar only` takes the Dock icon; with it shown no word moves the Dock icon (`a_file_that_changes_the_word_moves_no_dock_icon_while_the_window_is_shown` below).
        assert!(dock_moved(DockAndMenuBar, MenuBarOnly, false, false), "the Dock icon goes");
        assert!(dock_moved(MenuBarOnly, DockOnly, false, false), "and comes back");
        assert!(dock_moved(MenuBarOnly, DockAndMenuBar, false, false));
        assert!(!dock_moved(DockAndMenuBar, DockOnly, false, false), "the menu bar icon alone is the status item's, not the kind's");
        assert!(!dock_moved(DockOnly, DockAndMenuBar, false, false));
        for word in WORDS {
            assert!(!dock_moved(word, word, false, false), "{word:?}: a file that says the same asks for nothing");
        }
        // Over full-screen apps the Dock icon is gone whichever word the row has, so no word moves it.
        for (old, new) in [(DockAndMenuBar, MenuBarOnly), (MenuBarOnly, DockOnly), (DockOnly, DockAndMenuBar)] {
            assert!(!dock_moved(old, new, true, false), "{old:?} to {new:?} over full-screen apps");
        }
    }

    #[test]
    fn a_file_that_changes_the_word_moves_no_dock_icon_while_the_window_is_shown() {
        // A window that is shown has the Dock icon for every word, so a file that changes the word moves nothing while it is there.
        for (old, new) in [(DockAndMenuBar, MenuBarOnly), (MenuBarOnly, DockOnly), (DockOnly, DockAndMenuBar), (MenuBarOnly, DockAndMenuBar)] {
            assert!(!dock_moved(old, new, false, true), "{old:?} to {new:?} with the window shown");
        }
    }

    #[test]
    fn the_dump_for_the_scripts_says_nothing_while_both_icons_are_there() {
        assert_eq!(describe(presence(DockAndMenuBar, false, false)), None);
        assert_eq!(describe(presence(DockOnly, false, false)), Some("app icon: Dock only\n"));
        assert_eq!(describe(presence(MenuBarOnly, false, false)), Some("app icon: menu bar only\n"), "with the window away");
        assert_eq!(describe(presence(MenuBarOnly, false, true)), None, "and nothing while it is shown: both icons are there");
        assert_eq!(describe(presence(DockAndMenuBar, true, false)), Some("app icon: menu bar only\n"), "over full-screen apps the app is of the menu bar alone, and says so");
    }
}
