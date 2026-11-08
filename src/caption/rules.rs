//! What the window's own buttons are made of, with no window to draw them in: how much room they take at the right end of the top row, the three buttons and their pictures.
//!
//! A Mac draws the buttons of its windows itself (the traffic lights), and its title bar is the bar of the window. A Windows window of GPUI has no title bar of
//! the system (it is made without `WS_CAPTION`, whatever the title bar options say), so the buttons and the places that move the window are the app's to draw.
//! They stand at the right end of the bar (`build199_win_one_row_native`, the owner's «один ряд»): the bar IS the caption, one row as in every Windows app, the buttons as
//! wide as the system's own and as tall as the bar, and the bar keeps clear of them.

/// How wide one button is, in points: the width of the system's own.
pub(crate) const BUTTON_WIDTH: f32 = 46.0;

/// How wide the three are together: what the right end of the top row gives up to them.
pub(crate) const BUTTONS_WIDTH: f32 = 3.0 * BUTTON_WIDTH;

/// How high the place is that still moves the window while a sheet covers it, in points: the strip that the sheets of a Mac keep along their top (`settings_ui.rs`,
/// `welcome_ui.rs`), over the sheet. The buttons are over it at the right end, and are taller.
pub(crate) const COVER_HEIGHT: f32 = 28.0;

/// How much of the right end of the top row the buttons take, in points: nothing on a Mac, where the system draws its buttons at the left end of the bar, and nothing in
/// full screen, where the platform has no caption to hit-test. What stands in that row (the bar's right side, the head of a list at the right, the bar of a window with no tab)
/// keeps this much clear.
pub(crate) fn room(windows: bool, fullscreen: bool) -> f32 {
    if windows && !fullscreen { BUTTONS_WIDTH } else { 0.0 }
}

/// The three buttons of a caption, in the order Windows has them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Button {
    Minimize,
    Maximize,
    Close,
}

impl Button {
    pub(crate) const ALL: [Button; 3] = [Button::Minimize, Button::Maximize, Button::Close];

    /// A name for the button's element, which the window and a script find it by.
    pub(crate) fn id(self) -> &'static str {
        match self {
            Button::Minimize => "caption-minimize",
            Button::Maximize => "caption-maximize",
            Button::Close => "caption-close",
        }
    }

    /// The picture, a letter of the icon font that Windows draws its own caption buttons in (`Segoe MDL2 Assets`, which Windows 10 and 11 both have): the
    /// maximize button shows the restore picture while the window is maximized.
    pub(crate) fn glyph(self, maximized: bool) -> &'static str {
        match self {
            Button::Minimize => "\u{e921}",
            Button::Maximize if maximized => "\u{e923}",
            Button::Maximize => "\u{e922}",
            Button::Close => "\u{e8bb}",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_buttons_of_a_window_of_windows_take_the_right_end_of_its_bar_and_a_mac_or_a_window_in_full_screen_keeps_nothing_clear() {
        // Before build199 this was a row of 32 points of its own over the bar (`HEIGHT`, with the word `Cursio` in it): now the bar is the caption and the three buttons
        // take 138 points of its right end, as tall as the bar.
        assert_eq!(room(true, false), BUTTONS_WIDTH, "Windows draws the buttons in the bar's row");
        assert_eq!(BUTTONS_WIDTH, 138.0, "three buttons of the system's own width");
        assert_eq!(room(false, false), 0.0, "a Mac draws the traffic lights itself, at the left end of the bar");
        assert_eq!(room(false, true), 0.0);
        assert_eq!(room(true, true), 0.0, "in full screen the platform has no caption to hit-test");
    }

    #[test]
    fn a_window_that_a_test_draws_is_a_macs_whatever_system_runs_it_and_a_windows_one_is_read_through_the_as_forms() {
        // Before this, a Windows machine that ran the tests of the window drew them in the Windows shape, and the Mac's facts (one row with a list put away, the room for the traffic
        // lights) failed there as if they were broken.
        assert!(!crate::caption::windows_window(), "the tests of the window are the Mac's on every system");
    }

    #[test]
    fn the_buttons_are_minimize_maximize_and_close_with_the_pictures_of_the_system() {
        assert_eq!(Button::ALL, [Button::Minimize, Button::Maximize, Button::Close]);
        assert_eq!(Button::Minimize.glyph(false), "\u{e921}");
        assert_eq!(Button::Maximize.glyph(false), "\u{e922}");
        assert_eq!(Button::Maximize.glyph(true), "\u{e923}", "restore while the window is maximized");
        assert_eq!(Button::Close.glyph(false), "\u{e8bb}");
        let mut ids: Vec<&str> = Button::ALL.iter().map(|button| button.id()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 3, "no two buttons share a name");
    }
}
