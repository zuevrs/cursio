//! The keyboard of the pages: who has it, how it goes into the page that is shown and how it comes back to the window (row 21 of the plan for the Windows page). Which keys are the page's and which the window keeps
//! (its chords) is row 22's: `chords` says it, and `web` follows the web view's keys for it.
//!
//! WHERE THE KEYBOARD IS. The system keeps it in ONE window of a thread, the focus window (`GetFocus`), and the keys of the person go to that window. The window of the program is that window by itself (the system gives
//! it the keyboard when it is made the active window, and GPUI's window leaves that as it is). The page of a tab, made for the window's composition, has a window of its own, a `Chrome_WidgetWin_0` child of the window
//! in this program and this thread (one for each page, the hidden pages' hidden), and `MoveFocus` puts the keyboard in it. From then on no letter and no chord reaches the window's own handler: the page has them, and the
//! web view's `AcceleratorKeyPressed` is the one place where the window sees a key first (row 22). Nothing takes the keyboard back when an area that the window draws is clicked (GPUI's window answers only
//! `WM_MOUSEACTIVATE` and `WM_ACTIVATE` for the focus), so the window gives it back itself: the pane asks every frame who has it (`Host::holder`) and gives it back (`Host::focus(false)`) when the page is not wanted to have it.
//!
//! WHO HAS IT (`holder_of`, the same three answers as the Mac's). `Holder::Page`: a window of a page that is shown has it. `Holder::Window`: the window itself has it, or a window that is not a page's has it (another window of
//! the program), or the window is not one that the person types into (`types_into`): not the active one of its thread, which is when the person types in another program or in another window of this one and the system has
//! taken the focus window away, or minimized, which keeps no focus window and hears nothing. There is no keyboard here to lose or to give. `Holder::Nobody`: the window is one that the person types into and no window has
//! the keyboard, or a window of a page that is hidden has it: a letter then reaches nothing, and that was the Mac's fault of 2026-11-18 (`native_keyboard_tests.rs`: closing the tab that had the keyboard left the window deaf).
//!
//! NEVER LEFT WITH NOBODY. Four things keep it so, and none of them is the system's kindness. A page that is shown gives the keyboard back before it is hidden or let go of (`Keys::give_back`, called by `tabs::Stood`).
//! The keyboard that is found with nobody is given back, whether the page is wanted to have it or not, by the next frame (`Host::holder` says `Nobody`, and the pane calls `Host::focus`). A page that is asked to take
//! the keyboard and cannot (none is shown, or the web view refuses) leaves it with the window, never with nobody (`Tabs::focus`). And a window that the person does not type into is never given the keyboard and never has one
//! taken from it: `SetFocus` and `MoveFocus` in a window that is not in front would make it the active one in its own thread beside the program that the person is in, and in a minimized one they are refused.
//!
//! MEASURED (a scratch program with real pages in a GPUI window, Windows 11, web view runtime 157; keys were posted as messages, a person's keyboard was not tried). At the start the window is the focus window and the active
//! one. `MoveFocus` with the reason PROGRAMMATIC makes a visible `Chrome_WidgetWin_0` descendant the focus window before it returns, and a key posted to the focus window then does not reach GPUI's key handler; `SetFocus(window)`
//! puts the keyboard back at once and the next key is heard. A page that is hidden or closed while it has the keyboard hands it to the window in the same call: the system's kindness, not relied on. `SetFocus(NULL)` leaves the
//! window active with no focus window, which is `Nobody`: a posted key then arrives at the active window as `WM_SYSKEYDOWN`. `SetFocus` answers NULL when no window had the keyboard before it, which the binding turns into an
//! error with the code 0, so what it did is read back (`focus_taken`) and not what it said. With another window of the thread active, a forced `MoveFocus` into the page made the program's window the active one again. A
//! minimized window stays the "active" one with no focus window, and `MoveFocus` and `SetFocus(window)` in it fail with E_INVALIDARG.

use super::super::Holder;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetActiveWindow, GetFocus, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{IsChild, IsIconic, IsWindowVisible};

/// What the tabs need of the window's keyboard.
pub(super) trait Keys {
    /// Who has the keyboard now.
    fn holder(&self) -> Holder;
    /// Whether the window is one that the person types into (`types_into`: the active window of its thread, and not minimized). A window that is not is not given the keyboard.
    fn active(&self) -> bool;
    /// The window has the keyboard again, if a window of a page has it or nobody does. Nothing is done where the window has it already or is not the one that the person types into.
    fn give_back(&self);
}

/// What the system says of the keyboard at one moment, asked about the window of the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Facts {
    /// The window of this thread that has the keyboard (`GetFocus`), none when no window of it does.
    pub(super) focus: Option<isize>,
    /// Whether that window is a child or a descendant of the program's window (`IsChild`): a window that a page made. Meant for a focus window only.
    pub(super) inside: bool,
    /// Whether that window is shown, and so is every window above it (`IsWindowVisible`). Meant for a focus window only.
    pub(super) visible: bool,
    /// The active window of this thread (`GetActiveWindow`), none when the person is typing in another program.
    pub(super) active: Option<isize>,
    /// Whether the program's window is minimized (`IsIconic`): it stays the active one when nothing else takes over, has no focus window and hears nothing.
    pub(super) minimized: bool,
}

/// Whether the person types into `window`: it is the active window of its thread and is not minimized. Only then is there a keyboard of the window's to lose, to give or to repair.
pub(super) fn types_into(window: isize, facts: Facts) -> bool {
    facts.active == Some(window) && !facts.minimized
}

/// Who has the keyboard of `window`, from what the system said.
pub(super) fn holder_of(window: isize, facts: Facts) -> Holder {
    if !types_into(window, facts) {
        return Holder::Window;
    }
    match facts.focus {
        None => Holder::Nobody,
        Some(focus) if focus == window || !facts.inside => Holder::Window,
        Some(_) if facts.visible => Holder::Page,
        Some(_) => Holder::Nobody,
    }
}

/// What the keyboard asks of the system: the answers, and the one call that gives the keyboard to a window. A test answers for it.
pub(super) trait System {
    /// What the system says now, about `window`.
    fn facts(&self, window: isize) -> Facts;
    /// The keyboard goes to `window`: an error, in the system's words, if it did not get it.
    fn set_focus(&self, window: isize) -> Result<(), String>;
}

/// What a call of `SetFocus` did, from what it answered (in words, if it was an error) and the window that has the keyboard afterwards: the window has it, or the call failed. `SetFocus` answers the window that had the
/// keyboard before it, and NULL when none had, which the binding turns into an error that has the code 0: that is no failure, which is why what it did is read back, and not what it said.
fn focus_taken(window: isize, answered: Result<(), String>, focus_now: Option<isize>) -> Result<(), String> {
    match (focus_now == Some(window), answered) {
        (true, _) => Ok(()),
        (false, Err(why)) => Err(why),
        (false, Ok(())) => Err("SetFocus: the window did not get the keyboard".to_string()),
    }
}

/// The system's own answers and its own call.
pub(super) struct Win32;

impl System for Win32 {
    fn facts(&self, window: isize) -> Facts {
        let parent = HWND(window as *mut _);
        // SAFETY: plain questions of this thread's own windows; a handle that is no window is answered with no.
        unsafe {
            let (focus, active) = (GetFocus(), GetActiveWindow());
            let held = !focus.0.is_null();
            Facts {
                focus: held.then_some(focus.0 as isize),
                inside: held && IsChild(parent, focus).as_bool(),
                visible: held && IsWindowVisible(focus).as_bool(),
                active: (!active.0.is_null()).then_some(active.0 as isize),
                minimized: IsIconic(parent).as_bool(),
            }
        }
    }

    fn set_focus(&self, window: isize) -> Result<(), String> {
        // SAFETY: a call that gives the keyboard to a window of this program and this thread, then a plain question; a handle that is no window is refused with an error.
        let (answered, now) = unsafe {
            let answered = SetFocus(Some(HWND(window as *mut _))).map(|_| ()).map_err(|why| format!("SetFocus: {}", super::runtime::words(&why)));
            (answered, GetFocus())
        };
        focus_taken(window, answered, (!now.0.is_null()).then_some(now.0 as isize))
    }
}

/// Who has the keyboard of `window`, asked of `system`.
pub(super) fn holder_in(system: &dyn System, window: isize) -> Holder {
    holder_of(window, system.facts(window))
}

/// Gives the keyboard to `window` if a window of a page has it or nobody does while it is the active window: the keyboard of the window's thread is the window's own afterwards. Where the window has it
/// already, or another window has it that is no page's, or the window is not the active one, nothing is done.
pub(super) fn give_back_in(system: &dyn System, window: isize) -> Result<(), String> {
    match holder_in(system, window) {
        Holder::Window => Ok(()),
        Holder::Page | Holder::Nobody => system.set_focus(window),
    }
}

/// The window's own handle: the one that gets the keyboard back.
pub(super) struct Owner(pub(super) isize);

impl Keys for Owner {
    fn holder(&self) -> Holder {
        holder_in(&Win32, self.0)
    }

    fn active(&self) -> bool {
        types_into(self.0, Win32.facts(self.0))
    }

    fn give_back(&self) {
        if let Err(why) = give_back_in(&Win32, self.0) {
            log::warn!("the keyboard was not given back to the window: {why}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    const WINDOW: isize = 0x1000;
    const PAGE: isize = 0x2000;
    const OTHER: isize = 0x3000;

    /// The system as one moment of it: what it answers, and what it was told to do.
    struct Moment {
        facts: Cell<Facts>,
        told: RefCell<Vec<isize>>,
        refuses: Cell<bool>,
    }

    impl Moment {
        fn new(facts: Facts) -> Moment {
            Moment { facts: Cell::new(facts), told: RefCell::new(Vec::new()), refuses: Cell::new(false) }
        }
    }

    impl System for Moment {
        fn facts(&self, _window: isize) -> Facts {
            self.facts.get()
        }

        fn set_focus(&self, window: isize) -> Result<(), String> {
            self.told.borrow_mut().push(window);
            if self.refuses.get() { Err("SetFocus: access is denied".to_string()) } else { Ok(()) }
        }
    }

    /// The window is the active one and `focus` is the window that has the keyboard: a child of the window (`inside`) that is shown or hidden.
    fn typing_in(focus: Option<isize>, inside: bool, visible: bool) -> Facts {
        Facts { focus, inside, visible, active: Some(WINDOW), minimized: false }
    }

    #[test]
    fn the_keyboard_is_the_pages_when_a_shown_window_of_a_page_has_it_and_nobodys_when_a_hidden_one_does() {
        assert_eq!(holder_of(WINDOW, typing_in(Some(PAGE), true, true)), Holder::Page);
        assert_eq!(holder_of(WINDOW, typing_in(Some(PAGE), true, false)), Holder::Nobody, "a window that is hidden cannot hear a key: a letter reaches nothing");
    }

    #[test]
    fn the_keyboard_is_the_windows_when_the_window_or_a_window_that_is_no_pages_has_it() {
        assert_eq!(holder_of(WINDOW, typing_in(Some(WINDOW), false, true)), Holder::Window);
        assert_eq!(holder_of(WINDOW, typing_in(Some(OTHER), false, true)), Holder::Window, "a window of the program that no page made is not a page's");
        assert_eq!(holder_of(WINDOW, typing_in(Some(OTHER), false, false)), Holder::Window, "and a hidden one of those is no page's either");
    }

    #[test]
    fn a_window_that_is_active_and_has_no_focus_window_has_nobody_to_type_into() {
        assert_eq!(holder_of(WINDOW, typing_in(None, false, false)), Holder::Nobody, "the Mac's fault of 2026-11-18: no window has the keyboard, and a letter reaches nothing");
    }

    #[test]
    fn a_window_that_is_not_the_active_one_has_no_keyboard_to_lose() {
        for focus in [None, Some(WINDOW), Some(PAGE), Some(OTHER)] {
            for active in [None, Some(OTHER)] {
                let facts = Facts { focus, inside: focus == Some(PAGE), visible: focus != Some(PAGE), active, minimized: false };
                assert_eq!(holder_of(WINDOW, facts), Holder::Window, "the person types in another program or another window ({facts:?}): nothing is the window's to repair");
            }
        }
    }

    #[test]
    fn a_window_that_is_minimized_has_no_keyboard_to_lose_or_to_repair() {
        // Measured: a minimized window stays the "active" one, has no focus window, and `MoveFocus` and `SetFocus` in it fail with E_INVALIDARG.
        for (focus, inside, visible) in [(None, false, false), (Some(WINDOW), false, true), (Some(PAGE), true, false), (Some(PAGE), true, true), (Some(OTHER), false, true)] {
            let facts = Facts { focus, inside, visible, active: Some(WINDOW), minimized: true };
            assert!(!types_into(WINDOW, facts), "{facts:?}");
            assert_eq!(holder_of(WINDOW, facts), Holder::Window, "{facts:?}: it hears nothing, so there is nothing to give back");
            let moment = Moment::new(facts);
            assert_eq!(give_back_in(&moment, WINDOW), Ok(()));
            assert!(moment.told.borrow().is_empty(), "{facts:?}: a call that the system refuses is not made");
        }
        assert!(types_into(WINDOW, typing_in(None, false, false)), "restored, it is one that the person types into");
        assert!(!types_into(WINDOW, Facts { active: Some(OTHER), ..typing_in(None, false, false) }), "another window is the active one");
        assert!(!types_into(WINDOW, Facts { active: None, ..typing_in(None, false, false) }), "the person is in another program");
    }

    #[test]
    fn a_set_focus_that_answers_none_because_no_window_had_the_keyboard_is_no_failure() {
        // Measured: after `SetFocus(NULL)` the call that gives the keyboard to the window works, and answers NULL, which the binding turns into an error with the code 0.
        let nothing_before = Err("SetFocus: the system said 0x00000000".to_string());
        assert_eq!(focus_taken(WINDOW, nothing_before.clone(), Some(WINDOW)), Ok(()), "the window has the keyboard afterwards: whatever the call said");
        assert_eq!(focus_taken(WINDOW, Ok(()), Some(WINDOW)), Ok(()));
        assert_eq!(focus_taken(WINDOW, nothing_before.clone(), None), nothing_before, "no window has it: the call's own words");
        assert_eq!(focus_taken(WINDOW, nothing_before.clone(), Some(PAGE)), nothing_before, "a page has it: the call's own words");
        assert_eq!(focus_taken(WINDOW, Ok(()), None), Err("SetFocus: the window did not get the keyboard".to_string()), "answered a window, and still none has it");
        assert_eq!(focus_taken(WINDOW, Ok(()), Some(OTHER)), Err("SetFocus: the window did not get the keyboard".to_string()), "answered a window, and another one has it");
    }

    #[test]
    fn the_keyboard_is_given_back_from_a_page_or_from_nobody_and_from_no_one_else() {
        for (facts, gives) in [
            (typing_in(Some(PAGE), true, true), true),
            (typing_in(Some(PAGE), true, false), true),
            (typing_in(None, false, false), true),
            (typing_in(Some(WINDOW), false, true), false),
            (typing_in(Some(OTHER), false, true), false),
            (Facts { focus: None, inside: false, visible: false, active: None, minimized: false }, false),
            (Facts { focus: Some(PAGE), inside: true, visible: true, active: Some(OTHER), minimized: false }, false),
            (Facts { focus: None, inside: false, visible: false, active: Some(WINDOW), minimized: true }, false),
        ] {
            let moment = Moment::new(facts);
            assert_eq!(give_back_in(&moment, WINDOW), Ok(()));
            assert_eq!(*moment.told.borrow(), if gives { vec![WINDOW] } else { Vec::new() }, "{facts:?}");
        }
    }

    #[test]
    fn a_refused_give_back_is_the_systems_words_and_leaves_the_decision_alone() {
        let moment = Moment::new(typing_in(Some(PAGE), true, true));
        moment.refuses.set(true);
        assert_eq!(give_back_in(&moment, WINDOW), Err("SetFocus: access is denied".to_string()));
        assert_eq!(holder_in(&moment, WINDOW), Holder::Page, "what it said of the keyboard is what the system said");
    }
}
