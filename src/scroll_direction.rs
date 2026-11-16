//! Which way the system turns a two-finger scroll. With natural scrolling (the Mac's default) the content follows the fingers; with it off the
//! content goes the other way, and GPUI hands over the content's way and not the fingers'. The swipe that shows and puts away the list of the tabs
//! (`sidebar::swipe`) is about the FINGERS ("swipe right at the left edge"), so the window asks here which way the system turned them and
//! turns the sign back (`sidebar::swipe::fingers_dx`).
//!
//! The setting is the system's own: the key `com.apple.swipescrolldirection` of the global preferences, 1 for natural and 0 for not. It is read
//! where the system keeps it, through the preferences API that a program already linked has, and never by starting a program. It is asked
//! once for each gesture, which is a few times a minute, so a person who changes it in the System Settings is heard at their next gesture,
//! with no restart. A system that does not have the key at all (it was never touched) is on its default, which is natural.
//!
//! Where there is no such setting (Windows and Linux) it is natural: nothing is turned about there, as it never was.

/// Whether natural scrolling is on: the content follows the fingers.
#[cfg(not(test))]
pub fn natural() -> bool {
    read().unwrap_or(true)
}

/// In a test the system is none of the test's business: a Mac that has natural scrolling off would turn every gesture that a test types, and the
/// same test would say two things on two Macs. It is natural unless the test says otherwise (`pretend::says`).
#[cfg(test)]
pub fn natural() -> bool {
    pretend::now()
}

/// What the system says, or none where it says nothing: no such key, or not a system that has one.
#[cfg(target_os = "macos")]
fn read() -> Option<bool> {
    use core_foundation::base::TCFType;
    use core_foundation::string::{CFString, CFStringRef};

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        static kCFPreferencesAnyApplication: CFStringRef;
        fn CFPreferencesGetAppBooleanValue(key: CFStringRef, application: CFStringRef, valid: *mut u8) -> u8;
    }

    let key = CFString::new("com.apple.swipescrolldirection");
    let mut valid = 0u8;
    // SAFETY: the key is a CFString that lives to the end of the call, the application is the system's own constant for the global preferences,
    // and `valid` is a byte of this frame that the call writes once. The call reads a preference and changes nothing.
    let on = unsafe { CFPreferencesGetAppBooleanValue(key.as_concrete_TypeRef(), kCFPreferencesAnyApplication, &mut valid) };
    (valid != 0).then_some(on != 0)
}

#[cfg(not(target_os = "macos"))]
fn read() -> Option<bool> {
    None
}

/// What a test says the system's setting is, for as long as it holds the guard. It is the TEST THREAD's, as the motion clock of a test is (`widgets::advance_clock`): a window
/// test runs its window on its own thread, and a test of another kind that runs beside it on another thread neither turns the setting under it nor finds it turned.
#[cfg(test)]
pub(crate) mod pretend {
    use std::cell::Cell;

    thread_local! {
        /// 0 is nothing said (natural), 1 is natural and 2 is not.
        static SAID: Cell<u8> = const { Cell::new(0) };
    }

    pub fn now() -> bool {
        SAID.get() != 2
    }

    /// The setting a test wants, given back to where a thread starts when the guard goes, so also when an assertion fails.
    pub struct Says(());

    pub fn says(natural: bool) -> Says {
        SAID.set(if natural { 1 } else { 2 });
        Says(())
    }

    impl Drop for Says {
        fn drop(&mut self) {
            SAID.set(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_test_finds_natural_scrolling_on_whatever_the_mac_it_runs_on_says() {
        assert!(natural());
    }

    #[test]
    fn a_test_can_say_it_is_off_and_the_guard_gives_it_back() {
        {
            let _off = pretend::says(false);
            assert!(!natural());
            let _on = pretend::says(true);
            assert!(natural());
        }
        // Both guards are gone: nothing is said, which is natural, and the next test finds it so.
        assert!(natural());
    }

    /// The real read goes through the preferences API of the system: it must link, run and say yes, no or nothing, and never panic or start a program. What it says is the
    /// setting of the Mac the test runs on, which no test may depend on.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_system_is_read_through_its_preferences_and_answers_yes_no_or_nothing() {
        let first = read();
        assert_eq!(read(), first, "asking twice in a row gives the same answer");
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn a_system_with_no_such_setting_is_natural() {
        assert_eq!(read(), None);
    }
}
