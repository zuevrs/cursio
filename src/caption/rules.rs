//! What the caption row of the window is made of, with no window to draw it in: how high it is and where, the three buttons and their pictures.
//!
//! A Mac draws the buttons of its windows itself (the traffic lights), and its title bar is the bar of the window. A Windows window of GPUI has no title bar of
//! the system (it is made without `WS_CAPTION`, whatever the title bar options say), so the buttons and the place that moves the window are the app's to draw.

/// How high the row is, in points: the height of the caption of a Windows window at 100 per cent.
pub(crate) const HEIGHT: f32 = 32.0;

/// How wide one button is, in points: the width of the system's own.
pub(crate) const BUTTON_WIDTH: f32 = 46.0;

/// How high the row is where the window is a Windows one (`windows`) and not in full screen: nothing on a Mac, where the system draws the buttons in the bar, and nothing
/// in full screen, where the platform has no caption to hit-test.
pub(crate) fn height(windows: bool, fullscreen: bool) -> f32 {
    if windows && !fullscreen { HEIGHT } else { 0.0 }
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
    fn a_window_of_windows_has_a_caption_row_and_a_mac_or_a_window_in_full_screen_has_none() {
        assert_eq!(height(true, false), HEIGHT, "Windows draws no buttons of its own in the window");
        assert_eq!(height(false, false), 0.0, "a Mac draws the traffic lights itself, in the bar");
        assert_eq!(height(false, true), 0.0);
        assert_eq!(height(true, true), 0.0, "in full screen the platform has no caption to hit-test");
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
