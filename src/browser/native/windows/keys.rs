//! The keyboard of the pages: which key is the page's and which is the window's, and who has the focus (rows 21 and 22 of the plan for the Windows page). So far only what row 11 needs of it is here: a page that is
//! shown gives the keyboard back to the window before it is hidden or let go of. The rest of the rule (which keys the page takes, how the focus goes into the page and out of it) is row 21's, and is not written yet.
//!
//! WHY IT IS FIRST. A click or a key that moves the keyboard into a page leaves the keyboard in a window of the page's, not in the window's own. When that window is hidden or ended the keyboard is in no window at
//! all: the window is no longer asked for what the person types, and no letter reaches anything (neither a field of the window nor a chord) until the person clicks again. That was the Mac's fault of 2026-11-18
//! (`native_keyboard_tests.rs`: closing the tab that had the keyboard left the window deaf). So a page that is shown gives the keyboard back before it is hidden, and a page that is not shown is never asked:
//! it cannot hold the keyboard, and a page of the background that is let go of must not take it from the page in front (`tabs::Stood`).
//!
//! MEASURED ON WINDOWS 11 (a scratch program, pages made for a composition): a page has a window of its own, a `Chrome_WidgetWin_0` child of the window (one for each page, the hidden pages' hidden). With the keyboard in
//! the window of the page that is shown, a page that is hidden with no give-back leaves the keyboard with the window all the same: the system moves it when the window that holds it is hidden. So the Mac's fault does
//! not show here in that form, and this rule is the guard that the row asks for; row 21 starts from these facts. Where the keyboard goes when the person clicks the page was not measured (no input was sent).

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};

/// What a page that is shown does before it is hidden or let go of.
pub(super) trait Keys {
    /// The window has the keyboard again, whichever of its windows had it.
    fn give_back(&self);
}

/// The window's own handle: the one that gets the keyboard back.
pub(super) struct Owner(pub(super) isize);

impl Keys for Owner {
    fn give_back(&self) {
        if let Err(why) = give_back(self.0) {
            log::warn!("the keyboard was not given back to the window: {why}");
        }
    }
}

/// Gives the keyboard to `window` unless it has it already (what it does then is nothing): the keyboard of the window's thread is the window's own afterwards, and no window of a page that is hidden next has it.
fn give_back(window: isize) -> Result<(), String> {
    let window = HWND(window as *mut _);
    // SAFETY: a question about the focus of this thread and a call that gives it to the window, which is this program's own; a handle that is no window is refused with an error.
    unsafe {
        if GetFocus() == window {
            return Ok(());
        }
        SetFocus(Some(window)).map(|_| ()).map_err(|why| format!("SetFocus: {}", super::runtime::words(&why)))
    }
}
