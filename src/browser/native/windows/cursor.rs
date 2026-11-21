//! The cursor of the page. A page that is drawn into the window's composition is no window of its own that the system asks for a cursor, so the web view says which one it wants (`CursorChanged`, and the system's own
//! number of it, `SystemCursorId`: one of the `IDC_*` cursors of the system), and the window shows it. The window's toolkit has a fixed list of cursors (`CursorStyle`), and on Windows it draws only some of the
//! system's for them (an arrow for every other style): the system's number is turned into the style that the toolkit draws as that cursor, and into the arrow where the toolkit has none. A cursor that the page
//! draws from an image of its own (`cursor: url(...)`) is no cursor of the system's: the web view's own documentation says that the number is 0 where custom cursors are used, and the toolkit cannot be given an image
//! (the web view's other call, `Cursor`, gives the page's cursor as a handle, which the toolkit has no way to show), so that cursor is lost and the arrow is shown. Which cursor the person sees on screen is a test for
//! a person; what is tested here is the number that the web view says and the style that it comes to.
//!
//! WHEN THE NUMBER COMES (read in a real window, with mouse messages that were posted to it: a real pointer is not proved to do the same). The web view says a cursor with the NEXT input of the mouse, and not with the
//! move that put the pointer on what asks for it: a lone move got no event in a wait of a second and a half, and the next move, even to the very same point, brought it; asked for at any other time, the number
//! is the one of the last event. The numbers that real pages said were the system's own (the hand 32649 for `pointer`, the beam 32513 for `text`, the cross 32515, the sign that says no 32648, the wait cursor
//! 32514, the arrow 32512), and 0 for `grab`, which is a picture. So the cursor is one move late: a pointer that stops at once after it crossed the edge of a link keeps the old cursor until the mouse moves
//! again. Sending the last move once more when the pointer has rested would bring the new one, and needs a frame that the window is asked for after the last move; it is not done here.

use gpui_kit::CursorStyle;
use windows::Win32::UI::WindowsAndMessaging::{IDC_ARROW, IDC_CROSS, IDC_HAND, IDC_IBEAM, IDC_NO, IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE, IDC_SIZEWE};
use windows::core::PCWSTR;

/// The system's cursors that the toolkit draws on Windows, and the style that is each of them. (The styles that the toolkit draws as these: the arrow, the I-beam, the cross, the hand, the two-way arrows and the sign
/// that says no. Its other styles are drawn as an arrow, and a cursor of the system's that none of its styles is drawn as is an arrow here: the wait cursor, the one that moves in four directions, the question mark.)
fn drawn() -> [(PCWSTR, CursorStyle); 9] {
    [
        (IDC_ARROW, CursorStyle::Arrow),
        (IDC_IBEAM, CursorStyle::IBeam),
        (IDC_CROSS, CursorStyle::Crosshair),
        (IDC_HAND, CursorStyle::PointingHand),
        (IDC_SIZEWE, CursorStyle::ResizeLeftRight),
        (IDC_SIZENS, CursorStyle::ResizeUpDown),
        (IDC_SIZENWSE, CursorStyle::ResizeUpLeftDownRight),
        (IDC_SIZENESW, CursorStyle::ResizeUpRightDownLeft),
        (IDC_NO, CursorStyle::OperationNotAllowed),
    ]
}

/// The style that stands for the system's cursor numbered `id` (what `SystemCursorId` says), the arrow where there is none: a number that is not one of the system's, and 0, which is a cursor of the page's own image.
pub(super) fn style_of(id: u32) -> CursorStyle {
    drawn().into_iter().find(|(cursor, _)| cursor.0 as usize == id as usize).map_or(CursorStyle::Arrow, |(_, style)| style)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{IDC_APPSTARTING, IDC_HELP, IDC_PIN, IDC_PERSON, IDC_SIZEALL, IDC_UPARROW, IDC_WAIT};

    /// The number that the web view says for a cursor of the system's.
    fn number(cursor: PCWSTR) -> u32 {
        cursor.0 as usize as u32
    }

    #[test]
    fn the_numbers_that_the_web_view_says_are_the_system_cursors_as_the_system_numbers_them() {
        // The system's own numbers, as its header gives them (`IDC_ARROW` is 32512 ... `IDC_HAND` is 32649); the web view's header says that `SystemCursorId` is one of them, and the constants of the binding are those.
        assert_eq!([number(IDC_ARROW), number(IDC_IBEAM), number(IDC_WAIT), number(IDC_CROSS), number(IDC_HAND), number(IDC_NO), number(IDC_SIZEALL)], [32512, 32513, 32514, 32515, 32649, 32648, 32646]);
        assert_eq!([number(IDC_SIZENWSE), number(IDC_SIZENESW), number(IDC_SIZEWE), number(IDC_SIZENS)], [32642, 32643, 32644, 32645]);
    }

    #[test]
    fn each_system_cursor_that_the_toolkit_draws_is_the_style_that_stands_for_it() {
        assert_eq!(style_of(32512), CursorStyle::Arrow);
        assert_eq!(style_of(32513), CursorStyle::IBeam);
        assert_eq!(style_of(32515), CursorStyle::Crosshair);
        assert_eq!(style_of(32649), CursorStyle::PointingHand);
        assert_eq!(style_of(32644), CursorStyle::ResizeLeftRight);
        assert_eq!(style_of(32645), CursorStyle::ResizeUpDown);
        assert_eq!(style_of(32642), CursorStyle::ResizeUpLeftDownRight);
        assert_eq!(style_of(32643), CursorStyle::ResizeUpRightDownLeft);
        assert_eq!(style_of(32648), CursorStyle::OperationNotAllowed);
    }

    #[test]
    fn a_cursor_of_the_system_that_the_toolkit_does_not_draw_is_the_arrow() {
        for cursor in [IDC_WAIT, IDC_UPARROW, IDC_SIZEALL, IDC_APPSTARTING, IDC_HELP, IDC_PIN, IDC_PERSON] {
            assert_eq!(style_of(number(cursor)), CursorStyle::Arrow, "{}", number(cursor));
        }
    }

    #[test]
    fn a_cursor_with_an_image_of_the_pages_own_and_a_number_that_is_nobodys_is_the_arrow() {
        assert_eq!(style_of(0), CursorStyle::Arrow, "the web view says 0 for a cursor that the page draws itself");
        assert_eq!(style_of(1), CursorStyle::Arrow);
        assert_eq!(style_of(u32::MAX), CursorStyle::Arrow);
    }
}
