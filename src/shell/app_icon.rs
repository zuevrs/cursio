//! Where Cursio's icon is, once the row `Show app icon` (`[menubar] icon` and `dock`, `config::ShowAppIcon`) and Over Full-Screen Apps are put together (his A1065a, b3176).
//!
//! Both ask the same thing of the system, the kind of app. The system lets an app come over one that has the whole screen only if the app has no Dock icon (an `Accessory` app), and
//! `Menu bar only` is that very kind chosen on purpose, so the Dock icon is there only where the row wants it and the window is not over full-screen apps. The icon in the menu bar is
//! there where the row wants it, and always where the Dock icon is not: an app with neither is found by nobody, and the menu of that icon (Settings, Quit) is the way back to it.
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

/// The icons that the row `show` asks for, and where the window is over full-screen apps (`over_fullscreen`) or not.
pub(super) fn presence(show: ShowAppIcon, over_fullscreen: bool) -> Presence {
    let dock = show != ShowAppIcon::MenuBarOnly && !over_fullscreen;
    Presence { dock, menu_bar: show != ShowAppIcon::DockOnly || !dock }
}

/// Whether the Dock icon is another one when the file moves from the word `old` to the word `new`. Only then is the system asked for a kind of app again: that takes the keyboard
/// away from the window, so a change of any other setting, or of the menu bar icon alone, must not ask.
pub(super) fn dock_moved(old: ShowAppIcon, new: ShowAppIcon, over_fullscreen: bool) -> bool {
    presence(old, over_fullscreen).dock != presence(new, over_fullscreen).dock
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
    /// Where Cursio's icon is now: what the row says, and whether the window is over full-screen apps.
    pub(super) fn presence(&self) -> Presence {
        presence(self.config.menubar.app_icon(), self.over_fullscreen)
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
        // The row, whether the window is over full-screen apps, and what is there: the Dock icon, the menu bar icon.
        let table = [
            (DockAndMenuBar, false, true, true),
            (DockOnly, false, true, false),
            (MenuBarOnly, false, false, true),
            (DockAndMenuBar, true, false, true),
            (DockOnly, true, false, true),
            (MenuBarOnly, true, false, true),
        ];
        for (show, over, dock, menu_bar) in table {
            assert_eq!(presence(show, over), Presence { dock, menu_bar }, "{show:?}, over full-screen apps: {over}");
        }
    }

    #[test]
    fn cursio_is_never_left_with_no_icon_at_all() {
        for show in WORDS {
            for over in [false, true] {
                let here = presence(show, over);
                assert!(here.dock || here.menu_bar, "{show:?}, over full-screen apps: {over}");
            }
        }
    }

    #[test]
    fn the_system_is_asked_for_a_kind_of_app_only_when_the_dock_icon_moves() {
        assert!(dock_moved(DockAndMenuBar, MenuBarOnly, false), "the Dock icon goes");
        assert!(dock_moved(MenuBarOnly, DockOnly, false), "and comes back");
        assert!(dock_moved(MenuBarOnly, DockAndMenuBar, false));
        assert!(!dock_moved(DockAndMenuBar, DockOnly, false), "the menu bar icon alone is the status item's, not the kind's");
        assert!(!dock_moved(DockOnly, DockAndMenuBar, false));
        for word in WORDS {
            assert!(!dock_moved(word, word, false), "{word:?}: a file that says the same asks for nothing");
        }
        // Over full-screen apps the Dock icon is gone whichever word the row has, so no word moves it.
        for (old, new) in [(DockAndMenuBar, MenuBarOnly), (MenuBarOnly, DockOnly), (DockOnly, DockAndMenuBar)] {
            assert!(!dock_moved(old, new, true), "{old:?} to {new:?} over full-screen apps");
        }
    }

    #[test]
    fn the_dump_for_the_scripts_says_nothing_while_both_icons_are_there() {
        assert_eq!(describe(presence(DockAndMenuBar, false)), None);
        assert_eq!(describe(presence(DockOnly, false)), Some("app icon: Dock only\n"));
        assert_eq!(describe(presence(MenuBarOnly, false)), Some("app icon: menu bar only\n"));
        assert_eq!(describe(presence(DockAndMenuBar, true)), Some("app icon: menu bar only\n"), "over full-screen apps the app is of the menu bar alone, and says so");
    }
}
