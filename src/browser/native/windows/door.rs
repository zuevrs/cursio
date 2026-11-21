//! The facts of the keyboard that the door tells (`cursio focus json`, row 29 of the plan for the Windows page): who holds the keyboard of the program's window, as the system has it, in the words of the Mac's
//! `KeyFacts`, so that a window whose letters reach nothing can say why. The door itself is not changed (`railstatus` hands the question to the window's main thread, and that thread asks here): this file is what
//! the Mac's `keyboard_facts` is, for Windows.
//!
//! WHAT EACH FACT IS. `app_active`: the window in front on the desktop (`GetForegroundWindow`) is one of this program's (its owner is this process). A window of the runtime, the inspector for one, is another process's,
//! so while it is in front the program is not active and no key reaches it. `key_window`: that window is also the active window of the thread (`GetActiveWindow`). `window`: the class of the active window of the
//! thread, else of the first window of it that is shown (the Mac's «the key window, else the main one, else the first of the app's own»), `none` where there is none (the window is hidden). `first_responder`: the
//! class of the window that has the keyboard (`GetFocus`, which is the calling thread's own focus window and so is asked on the window's main thread, where the door answers), `none` when no window of the thread
//! has it. The window itself having it (its class is `window`'s) is where a letter is heard; a window of a page having it (a `Chrome_WidgetWin_0`) is where a letter goes into the page; and `none` is where a
//! letter reaches nothing, which was the Mac's fault of 2026-11-18. `in_page`: the controller of a page of the window has the keyboard, by what the controller said (below). `marked_text`: none; whether a
//! character is still being composed is not asked here.
//!
//! THE CONTROLLER'S FLAG. The runtime has no call that says whether a controller has the keyboard (the header has `GotFocus` and `LostFocus` and no getter), so each page tells it when it changes (`held`, called by
//! the handlers of `web`) and the door reads what was told last. It is the controller's own word and the class of the focus window is the system's: they say the same where all is well, and a flag that stands
//! while another window has the keyboard is a page that did not tell it gave the keyboard up. The flags are kept for the thread of the windows (a handler runs on it, and so does the door's answer).
//!
//! MEASURED (a scratch program: a window of its own with the product's page in it, Windows 11, runtime 157.0.4341.60, in a scratch world). The desktop had no window in front (`GetForegroundWindow` answered none and
//! `SetForegroundWindow` was refused), so `app_active` and `key_window` were false all through and are NOT proved true here (they are tests with stand-ins); the other facts do not need the program in front, as the thread's own
//! active window and focus window are told while another program, or none, is in front. The window was the active one and had the keyboard from the start. `MoveFocus` (programmatic) made a `Chrome_WidgetWin_0`
//! descendant of the window the focus window before it returned, `SetFocus(window)` took the keyboard back at once, `SetFocus(NULL)` left no focus window, a page hidden while it had the keyboard gave it to the window
//! within the call, and a page closed gave it back as well. A window that was hidden stayed the active one of the thread, with no focus window. The controller's flag comes later than the system's fact: right after
//! `MoveFocus` it was still down and half a second later up, right after `SetFocus(window)` still up and half a second later down (`GotFocus` and `LostFocus` come through the window's queue), so a look in that moment finds
//! the flag a step behind the class of the focus window.

use super::super::KeyFacts;
use super::super::model::TabId;
use std::cell::RefCell;
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetActiveWindow, GetFocus};
use windows::Win32::UI::WindowsAndMessaging::{EnumThreadWindows, GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId, IsWindowVisible};
use windows::core::BOOL;

/// A window as the door sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Seen {
    /// The window's handle, as the number that it is.
    pub(super) handle: isize,
    /// The window's class, which is what the door tells of it.
    pub(super) class: String,
    /// Whether the window is one of this program's: its owner is this process.
    pub(super) ours: bool,
}

/// What the system says at one moment about the windows and the keyboard.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Moment {
    /// The window in front on the desktop (`GetForegroundWindow`), none where there is none.
    pub(super) front: Option<Seen>,
    /// The active window of this thread (`GetActiveWindow`), none when the person is in another program.
    pub(super) active: Option<Seen>,
    /// The first window of this thread that is shown, for when none is the active one (the program is behind).
    pub(super) own: Option<Seen>,
    /// The window of this thread that has the keyboard (`GetFocus`), none when no window of it has.
    pub(super) focus: Option<Seen>,
}

/// What the door asks of the system: one moment of it. A test answers for it.
pub(super) trait Desktop {
    fn moment(&self) -> Moment;
}

fn none() -> String {
    "none".to_string()
}

/// The facts of the keyboard at `desktop`'s moment. `held` says whether a page of a window has the keyboard, by what its controller told last.
pub(super) fn facts(desktop: &dyn Desktop, held: &dyn Fn(isize) -> bool) -> KeyFacts {
    let moment = desktop.moment();
    let front_is_ours = moment.front.as_ref().is_some_and(|front| front.ours);
    // The window in front is the thread's active one: a key goes to this window of the program.
    let key_window = matches!((&moment.front, &moment.active), (Some(front), Some(active)) if front.handle == active.handle);
    // The window that is told: the active one, else the first that is shown (as the Mac says the key window, else the main one, else the first of its own).
    let told = moment.active.as_ref().or(moment.own.as_ref());
    KeyFacts {
        app_active: front_is_ours,
        key_window,
        window: told.map_or_else(none, |window| window.class.clone()),
        first_responder: moment.focus.as_ref().map_or_else(none, |window| window.class.clone()),
        in_page: told.is_some_and(|window| held(window.handle)),
        marked_text: None,
    }
}

thread_local! {
    // The pages whose controller has the keyboard, each as its window and its tab. A window is one thread, and a handler of the system runs on it.
    static HELD: RefCell<Vec<(isize, TabId)>> = const { RefCell::new(Vec::new()) };
}

/// The controller of the page of `tab`, in `window`, took the keyboard (`has`) or gave it up. A handler of the system calls this, so it never panics: a list that is being used or is gone keeps what it had.
pub(super) fn held(window: isize, tab: TabId, has: bool) {
    let _ = HELD.try_with(|held| {
        if let Ok(mut held) = held.try_borrow_mut() {
            held.retain(|entry| *entry != (window, tab));
            if has {
                held.push((window, tab));
            }
        }
    });
}

/// Whether a page of `window` has the keyboard, by what its controller told last.
pub(super) fn held_in(window: isize) -> bool {
    HELD.try_with(|held| held.try_borrow().is_ok_and(|held| held.iter().any(|(at, _)| *at == window))).unwrap_or(false)
}

/// The system's own answers.
pub(super) struct Win32;

/// The first window of the thread `thread` that is shown, as the number that it is.
fn first_shown(thread: u32) -> Option<isize> {
    unsafe extern "system" fn each(window: HWND, found: LPARAM) -> BOOL {
        // SAFETY: `found` is the address of the `Option` that `first_shown` keeps on its stack for as long as the call that gave it here lasts.
        let found = unsafe { &mut *(found.0 as *mut Option<isize>) };
        // SAFETY: a plain question of a window that the system just named.
        if unsafe { IsWindowVisible(window) }.as_bool() {
            *found = Some(window.0 as isize);
            // The first is the one: the walk ends.
            return BOOL(0);
        }
        BOOL(1)
    }
    let mut found: Option<isize> = None;
    // SAFETY: the walk is of this thread's own windows and ends before the call does; the address is of the local above.
    let _ = unsafe { EnumThreadWindows(thread, Some(each), LPARAM(&mut found as *mut Option<isize> as isize)) };
    found
}

impl Desktop for Win32 {
    fn moment(&self) -> Moment {
        // SAFETY: plain questions of the desktop's front window and of this thread's own windows: a handle that is no window is answered with none, and the buffers are this function's own.
        unsafe {
            let process = GetCurrentProcessId();
            let seen = |window: HWND| -> Option<Seen> {
                if window.0.is_null() {
                    return None;
                }
                let mut owner = 0u32;
                GetWindowThreadProcessId(window, Some(&mut owner));
                let mut name = [0u16; 256];
                let length = usize::try_from(GetClassNameW(window, &mut name)).unwrap_or(0).min(name.len());
                Some(Seen { handle: window.0 as isize, class: String::from_utf16_lossy(&name[..length]), ours: owner == process })
            };
            let own = first_shown(GetCurrentThreadId()).and_then(|handle| seen(HWND(handle as *mut _)));
            Moment { front: seen(GetForegroundWindow()), active: seen(GetActiveWindow()), own, focus: seen(GetFocus()) }
        }
    }
}

/// What the system says of the keyboard of the program's window now.
pub(super) fn now() -> KeyFacts {
    facts(&Win32, &held_in)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    const WINDOW: isize = 0x1000;
    const PAGE: isize = 0x2000;
    const OTHER: isize = 0x3000;
    const GPUI: &str = "GpuiFast::Window";
    const CHROME: &str = "Chrome_WidgetWin_0";

    /// One moment, as the test says it is.
    struct Say(Moment);

    impl Desktop for Say {
        fn moment(&self) -> Moment {
            self.0.clone()
        }
    }

    fn window(handle: isize, class: &str, ours: bool) -> Option<Seen> {
        Some(Seen { handle, class: class.to_string(), ours })
    }

    /// The program is in front and its window is the active one; `focus` is the window that has the keyboard.
    fn typing_in(focus: Option<Seen>) -> Moment {
        Moment { front: window(WINDOW, GPUI, true), active: window(WINDOW, GPUI, true), own: window(WINDOW, GPUI, true), focus }
    }

    fn facts_of(moment: Moment, held: bool) -> KeyFacts {
        facts(&Say(moment), &|_| held)
    }

    fn keys(app_active: bool, key_window: bool, window: &str, first_responder: &str, in_page: bool) -> KeyFacts {
        KeyFacts { app_active, key_window, window: window.to_string(), first_responder: first_responder.to_string(), in_page, marked_text: None }
    }

    #[test]
    fn a_window_of_the_program_in_front_that_has_the_keyboard_itself_says_so() {
        let said = facts_of(typing_in(window(WINDOW, GPUI, true)), false);
        assert_eq!(said, keys(true, true, GPUI, GPUI, false), "the window is where a letter is heard: the first responder is the class of the window itself");
    }

    #[test]
    fn a_page_that_has_the_keyboard_is_told_by_the_class_of_its_window_and_by_its_controller() {
        let said = facts_of(typing_in(window(PAGE, CHROME, true)), true);
        assert_eq!(said, keys(true, true, GPUI, CHROME, true));
    }

    #[test]
    fn the_system_and_the_controller_may_disagree_and_each_is_told_as_it_said_it() {
        // A controller that did not tell it gave the keyboard up, while the window has it.
        let stale = facts_of(typing_in(window(WINDOW, GPUI, true)), true);
        assert_eq!((stale.first_responder.as_str(), stale.in_page), (GPUI, true));
        // A page that has the keyboard and has not told it yet.
        let early = facts_of(typing_in(window(PAGE, CHROME, true)), false);
        assert_eq!((early.first_responder.as_str(), early.in_page), (CHROME, false));
    }

    #[test]
    fn a_window_that_is_active_and_has_no_window_with_the_keyboard_says_none_which_is_where_a_letter_reaches_nothing() {
        let said = facts_of(typing_in(None), false);
        assert_eq!(said, keys(true, true, GPUI, "none", false));
    }

    #[test]
    fn a_program_that_is_not_in_front_is_not_active_and_says_the_window_it_has() {
        // Another program is in front: this thread has no active window and no focus window, and the first window that is shown is the one that is told.
        let behind = Moment { front: window(OTHER, "Notepad", false), active: None, own: window(WINDOW, GPUI, true), focus: None };
        assert_eq!(facts_of(behind, false), keys(false, false, GPUI, "none", false));
    }

    #[test]
    fn the_inspector_of_the_runtime_in_front_is_another_programs_window_and_the_program_is_not_active() {
        let inspector = Moment { front: window(OTHER, "Chrome_WidgetWin_1", false), active: None, own: window(WINDOW, GPUI, true), focus: None };
        let said = facts_of(inspector, false);
        assert!(!said.app_active && !said.key_window, "{said:?}");
    }

    #[test]
    fn a_window_of_the_program_that_is_in_front_but_is_not_the_active_one_of_the_thread_is_no_key_window() {
        // Another thread's window of this process is in front: the program is active, and the thread has no key window.
        let moment = Moment { front: window(OTHER, "Window of another thread", true), active: None, own: window(WINDOW, GPUI, true), focus: None };
        assert_eq!(facts_of(moment, false), keys(true, false, GPUI, "none", false));
    }

    #[test]
    fn a_program_with_no_window_shown_says_none_of_every_window() {
        let hidden = Moment { front: window(OTHER, "Notepad", false), ..Moment::default() };
        assert_eq!(facts_of(hidden, false), keys(false, false, "none", "none", false));
        assert_eq!(facts_of(Moment::default(), false), keys(false, false, "none", "none", false), "and a desktop with nothing in front");
    }

    #[test]
    fn the_flag_is_asked_for_the_window_that_is_told_and_for_no_other() {
        let asked = Cell::new(0isize);
        let said = facts(&Say(typing_in(window(PAGE, CHROME, true))), &|at| {
            asked.set(at);
            at == WINDOW
        });
        assert_eq!(asked.get(), WINDOW, "the window of the facts, not the one that has the keyboard");
        assert!(said.in_page);
        let behind = Moment { front: window(OTHER, "Notepad", false), active: None, own: window(WINDOW, GPUI, true), focus: None };
        assert!(!facts(&Say(behind), &|at| at == OTHER).in_page, "a window that is not the one told has nothing to say");
    }

    #[test]
    fn the_door_does_not_ask_whether_a_character_is_being_composed() {
        assert_eq!(facts_of(typing_in(window(WINDOW, GPUI, true)), true).marked_text, None);
    }

    #[test]
    fn the_flag_of_a_controller_stays_until_it_says_it_gave_the_keyboard_up() {
        assert!(!held_in(WINDOW), "no page has told anything");
        held(WINDOW, 1, true);
        assert!(held_in(WINDOW));
        assert!(!held_in(OTHER), "it is the flag of that window");
        held(WINDOW, 2, true);
        held(WINDOW, 1, false);
        assert!(held_in(WINDOW), "the second page still has it");
        held(WINDOW, 2, true);
        held(WINDOW, 2, false);
        assert!(!held_in(WINDOW), "a page that tells twice is one page");
        held(OTHER, 1, true);
        assert!(held_in(OTHER) && !held_in(WINDOW), "the same tab in another window is another page");
        held(OTHER, 1, false);
        held(OTHER, 1, false);
        assert!(!held_in(OTHER), "giving up what was not held is no matter");
    }

    #[test]
    fn a_program_with_no_window_of_its_own_asks_the_system_and_is_told_that_nothing_of_it_has_the_keyboard() {
        // The test program has no window and its thread has no focus: whatever is in front on the desktop is another program's.
        let moment = Win32.moment();
        assert!(moment.active.is_none() && moment.focus.is_none() && moment.own.is_none(), "{moment:?}");
        assert!(moment.front.as_ref().is_none_or(|front| !front.ours), "{moment:?}");
        assert_eq!(now(), keys(false, false, "none", "none", false));
    }
}
