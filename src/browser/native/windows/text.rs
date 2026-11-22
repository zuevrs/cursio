//! The text of the pages: what the person types into a page, and where the input method's windows stand while they do (row 25 of the plan for the Windows page). What is dragged into a page is `drops`' (row 26).
//!
//! WHO TYPES. The text of a page is made by the system for the page's own window and not by the host. The keyboard is in the page's widget window once the page has it (`keys`: a `Chrome_WidgetWin_0` of this program and this
//! thread), and the window's message loop (GPUI Fast's: `GetMessageW`, `TranslateMessage`, `DispatchMessageW`) translates the keys there as it does for any window of the thread: the characters of the layout in use, a
//! dead key and the key after it that make one character, what AltGr types, and an input method's composition (which works on that window's input context) all arrive in the page as the system makes them, and none of it
//! passes through the host. The host's part is two: it does not take the keys that are the text's (THE IME RULE), and it tells the page where it stands, because the input method's windows are put by that (THE CARET RECTANGLE).
//!
//! THE IME RULE. A key that an input method has taken is the page's, whatever is held; the window's chords are for the keys that the input method let through. The web view tells the host of each key before the page has it
//! (`AcceleratorKeyPressed`), and a key that an input method composes with comes there as the virtual key `VK_PROCESSKEY` (the system's name for it, with the scan code of the physical key), a character that a program or a
//! touch keyboard types comes as `VK_PACKET`, and the keys that switch an input method's mode (`VK_KANJI`, `VK_CONVERT`, `VK_HANGUL` and the others from `VK_HANGUL` to `VK_MODECHANGE`, Escape excepted) are its own. None of
//! them is a chord of the window, and `chords` leaves every one of them to the page: it names a key that no table of its own names by the scan code when Control or Alt is held, so a composing key on the place of `T`
//! with Control and Shift held would otherwise be the window's new-tab chord and be kept from the input method that was composing with it.
//!  - THE WINDOW HAS NO INPUT CONTEXT OF THE PAGE'S. GPUI Fast takes the input context away from its own window (`ImmAssociateContextEx(window, 0, 0)`) while the window has no text of its own that takes text, and gives it back
//!    (`IACE_DEFAULT`) when it has; both only for the window itself (`IACE_CHILDREN` is not given), so the page's widget window, which is a child, keeps its own. Before it takes it away it ends the composition that the
//!    context has (`CPS_COMPLETE`), but only when the window itself is the focus window, which it is not while a page has the keyboard: it never ends what the page is composing. MEASURED (a real page in a GPUI window, Windows 11,
//!    web view runtime 157, a field of the page focused by `MoveFocus`): the window has no input context and the page's widget window has one (closed, with no composition window and no candidate window set).
//!
//! THE CARET RECTANGLE. The web view has no call that names an input method, a caret or a candidate window (none of the words caret, candidate, TSF, IME or input method is in `WebView2.h`), so where the composition string and
//! the candidate window stand is the runtime's own, and the host can only make true what the runtime works that place out from: the caret is a rectangle that the page reports in its own pixels, and the runtime puts it on
//! the screen by where the page stands, which is where the page stands in its window (`put_Bounds`, in the window's client pixels) and where the window stands on the screen (what the runtime was last told, by
//! `NotifyParentWindowPositionChanged`). So the rule is the card, and the window:
//!  - THE PAGE STANDS WHERE THE CARD IS (`stand`). The rectangle that the page is given is the card's own, from the card's corner in the window's client pixels, to the far corner. A page that is given a rectangle from (0, 0) with its
//!    surface in the card is drawn in the card all the same, and believes that it is at the window's corner. MEASURED (the card at 50, 50 pixels of a window at 125 percent whose client origin is the screen point 125, 115, so the
//!    card's corner is the screen point 175, 165; the page's own report, and the system's windows): given the rectangle from (0, 0) the page says `screenX, screenY` of 100, 92 (CSS pixels, which is the window's corner) where
//!    the truth is 140, 132, a mouse event of the point 200, 148 of the page says the screen point 300, 240 where the truth is 340, 280, and the page's own context menu opens 50 pixels up and to the left of where it opens
//!    when the page is given the rectangle from the card's corner (its window at 358, 295 and at 408, 345, for a click at 425, 350); given it from the card's corner all of it says the truth.
//!  - THE PAGE IS TOLD WHEN THE WINDOW MOVES (`moved`). The runtime keeps the window's place from the last time that it was told and does not read it again. MEASURED: a window moved by 44, 43 pixels with the page not told leaves the
//!    page saying 140, 132 where the truth is now 175, 166, and told (`NotifyParentWindowPositionChanged`, after the move) it says 175, 166. The window's place is asked of the system in every frame that places the pages
//!    (`Page::place`: the screen point of the window's client origin), and a page that stands is told the first time that it stands (a window may have moved since the page
//!    was made) and whenever that is not the place that it was told; a page that is hidden is told nothing, and when it stands again it is told if the window is elsewhere than where it was told.
//!
//! NOT PROVED HERE (a hidden desktop has no input method and no hand): a real composition (a Japanese, Chinese or Korean input method's string, and where its candidate window stands under the caret, with the card at the
//! window's corner and not), a dead key and AltGr on a real keyboard, the touch keyboard and the emoji panel (`VK_PACKET`), voice typing, a window moved by its title bar with the mouse (the frames that follow it) and
//! to another screen of another scale, and Windows 10. A person's test: with an input method that has candidates on, click into a field of a page that has the sidebar beside it (the card is not at the window's corner),
//! type, and see the candidate window under the caret; open and close the sidebar while the composition is open, and move the window to the other screen, and see it follow.

use super::web::its;
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::ClientToScreen;

/// The rectangle that a page is given for the card that stands at `left`, `top` in the window's client pixels and is `width` by `height`: the card's own, from its corner to its far corner (THE CARET RECTANGLE).
fn frame(left: i32, top: i32, width: i32, height: i32) -> RECT {
    RECT { left, top, right: left.saturating_add(width), bottom: top.saturating_add(height) }
}

/// The page is told to stand where the card is (`frame`). A refusal comes back as its words.
pub(super) fn stand(controller: &ICoreWebView2Controller, left: i32, top: i32, width: i32, height: i32) -> Result<(), String> {
    // SAFETY: a call on an interface that is alive, from the thread that made it; the rectangle is passed by value.
    unsafe { controller.SetBounds(frame(left, top, width, height)) }.map_err(its("SetBounds"))
}

/// Where the window stands on the screen: the screen point of its client origin, which the pages' own places are counted from (`stand`). None where the system cannot say (a window that is gone).
pub(super) fn window_corner(window: isize) -> Option<(i32, i32)> {
    let mut at = POINT { x: 0, y: 0 };
    // SAFETY: the call writes one `POINT` through the pointer, which is a local that is there for the whole call; a window that is not there is the call's failure, which is the answer.
    unsafe { ClientToScreen(HWND(window as *mut _), &mut at) }.as_bool().then_some((at.x, at.y))
}

/// The page is told that its window has moved on the screen: it does not read the window's place again, and puts its own windows (a menu, the input method's) by the last that it was told. A refusal comes back as its words.
pub(super) fn moved(controller: &ICoreWebView2Controller) -> Result<(), String> {
    // SAFETY: a call on an interface that is alive, from the thread that made it.
    unsafe { controller.NotifyParentWindowPositionChanged() }.map_err(its("NotifyParentWindowPositionChanged"))
}

#[cfg(test)]
mod tests {
    use super::super::stand_in;
    use super::*;
    use std::sync::atomic::Ordering;

    #[test]
    fn the_caret_rectangle_is_the_card_from_its_corner_to_its_far_corner() {
        let rectangle = frame(50, 60, 700, 500);
        assert_eq!((rectangle.left, rectangle.top, rectangle.right, rectangle.bottom), (50, 60, 750, 560));
        let at_the_corner = frame(0, 0, 840, 600);
        assert_eq!((at_the_corner.left, at_the_corner.top, at_the_corner.right, at_the_corner.bottom), (0, 0, 840, 600));
    }

    #[test]
    fn a_page_is_stood_where_the_card_is_and_not_at_the_windows_corner() {
        let (controller, seen) = stand_in::controller();
        stand(&controller, 50, 60, 700, 500).expect("the controller takes it");
        assert_eq!(seen.stood_at(), [(50, 60, 750, 560)], "the card's corner and size in the window's own pixels: the origin is not (0, 0)");
    }

    #[test]
    fn a_window_that_is_not_there_cannot_say_where_it_stands() {
        assert_eq!(window_corner(0), None, "no window, no place: the pages are left with what they were told");
    }

    #[test]
    fn a_page_that_is_refused_its_place_says_so_in_words() {
        let (controller, seen) = stand_in::controller();
        seen.bounds_refused.store(true, Ordering::Relaxed);
        let why = stand(&controller, 0, 0, 10, 10).expect_err("the controller refuses");
        assert!(why.starts_with("SetBounds: "), "{why}");
    }

    #[test]
    fn a_page_is_told_that_its_window_has_moved_and_a_refusal_says_so_in_words() {
        let (controller, seen) = stand_in::controller();
        moved(&controller).expect("the controller takes it");
        moved(&controller).expect("and takes it again");
        assert_eq!(seen.notified.load(Ordering::Relaxed), 2);
        seen.notice_refused.store(true, Ordering::Relaxed);
        let why = moved(&controller).expect_err("the controller refuses");
        assert!(why.starts_with("NotifyParentWindowPositionChanged: "), "{why}");
    }
}
