//! What the window's own buttons are made of, with no window to draw them in: how much room they take at the right end of the top row, the three buttons and their pictures.
//!
//! A Mac draws the buttons of its windows itself (the traffic lights), and its title bar is the bar of the window. A Windows window of GPUI has no title bar of
//! the system (it is made without `WS_CAPTION`, whatever the title bar options say), so the buttons and the places that move the window are the app's to draw.
//! They stand at the right end of the bar (`build199_win_one_row_native`, the owner's «один ряд»): the bar IS the caption, one row as in every Windows app, the buttons as
//! wide as the system's own and as tall as the bar, and the bar keeps clear of them.

use crate::theme::Theme;
use gpui_kit::{Hsla, WindowControlArea, rgba, white};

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

/// Whether the Zoom command restores a window and does not maximize it: where the zoom that the window has of the system only maximizes (GPUI's Windows window: `zoom_window` is a
/// `SW_MAXIMIZE`, while a Mac's takes the window back as well) and the window is maximized already, so that the command is not one that does nothing there. The middle button of the
/// caption does both, by the system's own hit test (`HTMAXBUTTON`); this is the command's way to the same two.
pub(crate) fn zoom_restores(only_maximizes: bool, maximized: bool) -> bool {
    only_maximizes && maximized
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

    /// What the platform's hit test answers over the button (`window_control_area`): `HTMINBUTTON`, `HTMAXBUTTON` (and with it the snap layouts of Windows 11, which open from the
    /// maximize button) and `HTCLOSE`. The buttons of the bar and the buttons of the pill (`pill.rs`) say it through here, so that the pill is the same buttons in another place.
    pub(crate) fn area(self) -> WindowControlArea {
        match self {
            Button::Minimize => WindowControlArea::Min,
            Button::Maximize => WindowControlArea::Max,
            Button::Close => WindowControlArea::Close,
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

    /// How the button looks while the pointer does `pointer` to it, in a window that is the one in front (`active`) or is not: a window's own buttons are quiet ink on the bar
    /// and nothing else until the pointer is on one. At rest no fill, the picture in the second ink of the window and in the third while the window is not in front (the
    /// `text_dim` and `text_faint` of the ladder, which are Cursor's 74 and 62 per cent). Pointed at, minimize and maximize are washed with a tenth of the text's own colour (white on a
    /// dark look, dark on a light one, as Cursor washes its own) and the picture does not change; close is the red that the system and Cursor give it,
    /// `rgba(232,17,35,.9)`, with a white picture, in either look, since that red is the system's and not a colour of the look. Pressed, the wash is a share firmer and the red a share
    /// quieter, as the system's own pressed close is quieter than its hover. A pointer that is on a button is on it whatever window it is in: pointed at or pressed, the button
    /// looks the same in a window that is not in front.
    pub(crate) fn look(self, theme: &Theme, pointer: Pointer, active: bool) -> Look {
        let wash = |share: f32| Hsla { a: share, ..theme.text };
        match (self, pointer) {
            (_, Pointer::Away) => Look { fill: None, ink: if active { theme.text_dim } else { theme.text_faint } },
            (Button::Close, Pointer::Over) => Look { fill: Some(close_red()), ink: white() },
            (Button::Close, Pointer::Down) => Look { fill: Some(Hsla { a: CLOSE_RED_PRESSED, ..close_red() }), ink: white() },
            (_, Pointer::Over) => Look { fill: Some(wash(HOVER_SHARE)), ink: theme.text_dim },
            (_, Pointer::Down) => Look { fill: Some(wash(PRESS_SHARE)), ink: theme.text_dim },
        }
    }
}

/// The red under the picture of close while the pointer is on it: `rgba(232,17,35,.9)`, the red that the system gives its close button and that Cursor gives its own.
fn close_red() -> Hsla {
    rgba(0xe81123e6).into()
}

/// How much of that red a pressed close keeps: its alpha, as a share of one.
const CLOSE_RED_PRESSED: f32 = 0.72;

/// How much of the text's own colour a pointed-at minimize or maximize is washed with, and a pressed one: a tenth, as Cursor's, and a share firmer.
const HOVER_SHARE: f32 = 0.10;
const PRESS_SHARE: f32 = 0.16;

/// What the pointer does to a button: it is away from it, on it, or on it with the button down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pointer {
    Away,
    Over,
    Down,
}

/// How a button looks in one state: the fill behind its picture (none while the pointer is away from it) and the colour of the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Look {
    pub(crate) fill: Option<Hsla>,
    pub(crate) ink: Hsla,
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
    fn the_zoom_command_restores_a_maximized_window_where_the_system_only_maximizes_and_does_what_it_did_anywhere_else() {
        assert!(zoom_restores(true, true), "a maximized window of Windows is restored, as its middle button restores it: the system's zoom would maximize it again, which is nothing");
        assert!(!zoom_restores(true, false), "a window that is not maximized is maximized");
        assert!(!zoom_restores(false, true), "a Mac's own zoom takes the window back");
        assert!(!zoom_restores(false, false), "and takes it out");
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

    #[test]
    fn each_button_says_the_place_of_the_system_it_stands_for_so_that_the_snap_layouts_open_from_the_maximize_button_wherever_it_is_drawn() {
        // HTMINBUTTON, HTMAXBUTTON (the snap layouts of Windows 11 open over it) and HTCLOSE: one place of the system each, in the bar and in the pill alike.
        assert_eq!(Button::Minimize.area(), WindowControlArea::Min);
        assert_eq!(Button::Maximize.area(), WindowControlArea::Max);
        assert_eq!(Button::Close.area(), WindowControlArea::Close);
        let places: Vec<WindowControlArea> = Button::ALL.iter().map(|button| button.area()).collect();
        assert_eq!(places.len(), 3, "a place for each button");
        assert!(!places.contains(&WindowControlArea::Drag), "no button is a place that moves the window");
    }

    #[test]
    fn a_button_looks_by_what_the_pointer_does_to_it_and_by_whether_its_window_is_in_front_on_both_themes() {
        use crate::theme::{Appearance, contrast};
        for appearance in [Appearance::Light, Appearance::Dark] {
            let theme = Theme::new(appearance);
            for button in Button::ALL {
                let name = format!("{button:?} on {appearance:?}");
                let look = |pointer, active| button.look(&theme, pointer, active);
                let close = button == Button::Close;
                // At rest there is no fill, and the picture in a window that is not in front is quieter than in one that is, and still one that is found.
                assert_eq!(look(Pointer::Away, true), Look { fill: None, ink: theme.text_dim }, "{name}: at rest");
                assert_eq!(look(Pointer::Away, false), Look { fill: None, ink: theme.text_faint }, "{name}: at rest, the window not in front");
                // The inks are shares of the text colour, so each is laid on the ground before the two are compared (`theme::contrast` takes solid colours).
                let ground = Hsla { a: 1.0, ..theme.ground };
                let (rest, quiet) = (crate::theme::over(theme.text_dim, ground), crate::theme::over(theme.text_faint, ground));
                assert!(contrast(ground, quiet) < contrast(ground, rest), "{name}: quieter when the window is not in front");
                assert!(contrast(ground, quiet) >= 3.0, "{name}: and still found (3 to 1)");
                // The pointer that is on a button is on it in whatever window it is.
                for pointer in [Pointer::Over, Pointer::Down] {
                    assert_eq!(look(pointer, true), look(pointer, false), "{name}: {pointer:?}");
                }
                // Pointed at and pressed: a fill under the picture, the press another one, the picture the same, and on neither is it lost (3 to 1, the floor for a picture), the fill laid
                // over the ground it covers.
                let (over, down) = (look(Pointer::Over, true), look(Pointer::Down, true));
                assert_ne!(down.fill, over.fill, "{name}: pressed is not pointed at");
                assert_eq!(down.ink, over.ink, "{name}: the ink does not change under the press");
                for state in [over, down] {
                    let fill = crate::theme::over(state.fill.expect("a fill under the pointer"), ground);
                    assert!(contrast(fill, crate::theme::over(state.ink, fill)) >= 3.0, "{name}: the picture is found on its fill");
                }
                if !close {
                    assert!(down.fill.unwrap().a > over.fill.unwrap().a, "{name}: a step firmer than the wash");
                }
            }
        }
    }
}
