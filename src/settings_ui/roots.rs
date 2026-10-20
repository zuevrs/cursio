//! The folders to look in, on the Projects page: how a folder the page offers is drawn, and the home folder it offers them from.

use crate::theme::Theme;
use crate::widgets;
use gpui_kit::component::button::Button;
use gpui_kit::{ElementId, SharedString};
use std::path::PathBuf;

/// The word before the folders that the page offers: they are suggestions, and a press adds one (P3-11 of the third audit: "Look in"
/// over a filled chip read as a folder that is searched already, and might never be pressed).
pub(super) const SUGGESTED: &str = "Suggested:";

/// What the chip of a suggested folder says: the folder, with the plus that a press adds it by.
pub(super) fn suggestion_words(shown: &str) -> String {
    format!("+ {shown}")
}

/// A folder that is there and not named yet, offered to be named with a press. It is a chip with a fill, as the buttons beside it
/// have one: a word with nothing round it is read as a word and not as something to press (the second audit, `P2-17`: `~/Projects`
/// looked like a line of text). The box is the chip's: 26 points high, more than the 24 that a press needs, and as wide as its words.
pub(super) fn suggestion(id: impl Into<ElementId>, label: impl Into<SharedString>, theme: Theme) -> Button {
    widgets::chip(id, label, true, theme)
}

/// The home folder that the page offers folders from and checks a typed one against. A test says its own (`set_test_home`): it is
/// the process's `HOME` that the other tests read, so it is never set for the whole process.
pub(super) fn home() -> Option<PathBuf> {
    #[cfg(test)]
    if let Some(home) = TEST_HOME.with(|slot| slot.borrow().clone()) {
        return Some(home);
    }
    crate::procinfo::home()
}

#[cfg(test)]
thread_local! {
    static TEST_HOME: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub(super) fn set_test_home(home: Option<PathBuf>) {
    TEST_HOME.with(|slot| *slot.borrow_mut() = home);
}
