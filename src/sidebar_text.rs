//! How big the text of the sidebar's rows is: the title of a tab in the list, the title of a session (the group `Earlier` of the list, and the Sessions panel that is the same rows)
//! and the line that stands under a title.
//!
//! The key `sidebar_text_size` is a number of points from `LEAST` to `MOST`. Where it is not written the size is the system's: System Settings, Appearance, Sidebar icon size
//! (small, medium or large), which a Mac keeps as the global preference `NSTableViewDefaultSizeMode` and which sizes the text of every sidebar on it. It is read where the system
//! keeps it, through the preferences API that a program already linked has (nothing is started, as `scroll_direction` does), and at most once in `ASKED_EVERY`, so a person who changes
//! it in System Settings is heard within seconds, with no restart. Medium is the 13 points that a title has always had, so a Mac that was never touched sees no change. Where there is no
//! such setting (Windows, Linux, a test) the system is medium.
//!
//! The rows keep the height they have, so the sizes stop at `MOST`, where a title and the line under it still stand in the tallest of them.

/// The least size the key takes, in points (the key is the file's, `config`).
pub const LEAST: u32 = crate::config::SIDEBAR_TEXT_LEAST;
/// The most size the key takes: a row keeps its height, and this is the size that its title and the line under it still stand in the tallest row with.
pub const MOST: u32 = crate::config::SIDEBAR_TEXT_MOST;

/// How big the system says its sidebars are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemSize {
    Small,
    Medium,
    Large,
}

impl SystemSize {
    /// The mode that the Mac writes: 1 is small, 2 is medium and 3 is large; any other number is no size of the system's and is read as medium.
    fn of_mode(mode: i64) -> Self {
        match mode {
            1 => Self::Small,
            3 => Self::Large,
            _ => Self::Medium,
        }
    }

    /// The size of a title that goes with it, in points: medium is what the list has always had.
    pub fn points(self) -> u32 {
        match self {
            Self::Small => 12,
            Self::Medium => 13,
            Self::Large => 14,
        }
    }
}

/// How big a title is for what the file says (`None` is not written: the system's size). A number outside the range is the nearest end of it.
pub fn title(setting: Option<u32>, system: SystemSize) -> f32 {
    setting.map_or(system.points(), |points| points.clamp(LEAST, MOST)) as f32
}

/// How big the line under a title is: two points under it, as it always was (11 under 13).
pub fn line(title: f32) -> f32 {
    title - 2.0
}

/// What the stepper of Settings writes for a step down or up from what the file says: the size one point away, or none where that is past the range. A size that is the system's own
/// is written as no size at all, so that stepping back onto it follows the system again.
pub fn stepped(setting: Option<u32>, system: SystemSize, up: bool) -> Option<Option<u32>> {
    let now = title(setting, system) as u32;
    let to = if up { now + 1 } else { now.checked_sub(1)? };
    (LEAST..=MOST).contains(&to).then(|| (to != system.points()).then_some(to))
}

/// How big the system's sidebars are now.
#[cfg(not(test))]
pub fn system() -> SystemSize {
    use std::cell::Cell;
    use std::time::{Duration, Instant};

    /// How long what the system said is believed: the rows of a list ask for every frame, and a preference is read from where the system keeps it.
    const ASKED_EVERY: Duration = Duration::from_secs(3);
    thread_local! {
        static SAID: Cell<Option<(Instant, SystemSize)>> = const { Cell::new(None) };
    }
    SAID.with(|said| match said.get() {
        Some((at, size)) if at.elapsed() < ASKED_EVERY => size,
        _ => {
            let size = read().map_or(SystemSize::Medium, SystemSize::of_mode);
            said.set(Some((Instant::now(), size)));
            size
        }
    })
}

/// In a test the system is none of the test's business: a Mac that has a large sidebar would size every row that a test measures, and the same test would say two things on two Macs.
/// It is medium unless the test says otherwise (`pretend::says`).
#[cfg(test)]
pub fn system() -> SystemSize {
    pretend::now()
}

/// What the system says, or none where it says nothing: no such key, or not a system that has one.
#[cfg(target_os = "macos")]
fn read() -> Option<i64> {
    use core_foundation::base::TCFType;
    use core_foundation::string::{CFString, CFStringRef};

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        static kCFPreferencesAnyApplication: CFStringRef;
        fn CFPreferencesGetAppIntegerValue(key: CFStringRef, application: CFStringRef, valid: *mut u8) -> isize;
    }

    // The name of the preference is spelled as a name and not as a text: the system reads it and no person does, and a literal with capitals is taken for a sentence of the window.
    let key = CFString::new(stringify!(NSTableViewDefaultSizeMode));
    let mut valid = 0u8;
    // SAFETY: the key is a CFString that lives to the end of the call, the application is the system's own constant for the global preferences, and `valid` is a byte of this frame
    // that the call writes once. The call reads a preference and changes nothing.
    let mode = unsafe { CFPreferencesGetAppIntegerValue(key.as_concrete_TypeRef(), kCFPreferencesAnyApplication, &mut valid) };
    (valid != 0).then_some(mode as i64)
}

#[cfg(not(target_os = "macos"))]
fn read() -> Option<i64> {
    None
}

/// What a test says the system's size is, for as long as it holds the guard. It is the TEST THREAD's (a window test runs its window on its own thread), so another test that runs beside it
/// neither turns the size under it nor finds it turned.
#[cfg(test)]
pub(crate) mod pretend {
    use super::SystemSize;
    use std::cell::Cell;

    thread_local! {
        static SAID: Cell<Option<SystemSize>> = const { Cell::new(None) };
    }

    pub fn now() -> SystemSize {
        SAID.get().unwrap_or(SystemSize::Medium)
    }

    /// The size a test wants, given back to where a thread starts when the guard goes, so also when an assertion fails.
    pub struct Says(());

    pub fn says(size: SystemSize) -> Says {
        SAID.set(Some(size));
        Says(())
    }

    impl Drop for Says {
        fn drop(&mut self) {
            SAID.set(None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_is_the_systems_size_until_the_file_says_a_number() {
        assert_eq!(title(None, SystemSize::Medium), 13.0, "a Mac that was never touched sees the 13 points a title always had");
        assert_eq!(title(None, SystemSize::Small), 12.0);
        assert_eq!(title(None, SystemSize::Large), 14.0);
        assert_eq!(title(Some(15), SystemSize::Small), 15.0, "a number wins over the system");
        assert_eq!(title(Some(12), SystemSize::Large), 12.0);
    }

    #[test]
    fn a_number_outside_the_range_is_the_nearest_end_of_it() {
        assert_eq!(title(Some(3), SystemSize::Medium), LEAST as f32);
        assert_eq!(title(Some(90), SystemSize::Medium), MOST as f32);
    }

    #[test]
    fn the_line_under_a_title_is_two_points_under_it() {
        assert_eq!(line(13.0), 11.0, "the 11 points of the line that the list has always had");
        assert_eq!(line(title(Some(MOST), SystemSize::Medium)), MOST as f32 - 2.0);
    }

    #[test]
    fn the_system_sizes_read_as_the_modes_the_mac_writes() {
        assert_eq!(SystemSize::of_mode(1), SystemSize::Small);
        assert_eq!(SystemSize::of_mode(2), SystemSize::Medium);
        assert_eq!(SystemSize::of_mode(3), SystemSize::Large);
        assert_eq!(SystemSize::of_mode(0), SystemSize::Medium, "a mode that is none of the three is no size of the system's");
        assert_eq!(SystemSize::of_mode(-4), SystemSize::Medium);
    }

    #[test]
    fn a_step_goes_one_point_and_stepping_onto_the_systems_size_follows_the_system_again() {
        let system = SystemSize::Medium;
        assert_eq!(stepped(None, system, true), Some(Some(14)), "from the system's 13, up is 14 written");
        assert_eq!(stepped(None, system, false), Some(Some(12)));
        assert_eq!(stepped(Some(14), system, false), Some(None), "back onto 13 is the system's size, written as none");
        assert_eq!(stepped(Some(12), system, true), Some(None));
        assert_eq!(stepped(Some(11), system, true), Some(Some(12)));
        // A number that the file has outside the range steps from its nearest end.
        assert_eq!(stepped(Some(40), system, false), Some(Some(MOST - 1)));
    }

    #[test]
    fn there_is_no_step_past_either_end() {
        let system = SystemSize::Medium;
        assert_eq!(stepped(Some(MOST), system, true), None);
        assert_eq!(stepped(Some(LEAST), system, false), None);
        // The system's size may itself be at an end of the range (none here, but the step must hold wherever it is).
        assert_eq!(stepped(None, SystemSize::Small, false), Some(Some(LEAST)));
        assert_eq!(stepped(Some(LEAST), SystemSize::Small, true), Some(None), "12 is a small system's own size");
    }

    #[test]
    fn a_test_finds_a_medium_system_whatever_the_mac_it_runs_on_says() {
        assert_eq!(system(), SystemSize::Medium);
    }

    #[test]
    fn a_test_can_say_the_system_is_large_and_the_guard_gives_it_back() {
        {
            let _large = pretend::says(SystemSize::Large);
            assert_eq!(system(), SystemSize::Large);
            assert_eq!(title(None, system()), 14.0);
        }
        assert_eq!(system(), SystemSize::Medium);
    }

    /// The real read goes through the preferences API of the system: it must link, run and say a number or nothing, and never panic or start a program. What it says is the setting of the
    /// Mac the test runs on, which no test may depend on.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_system_is_read_through_its_preferences_and_answers_a_number_or_nothing() {
        let first = read();
        assert_eq!(read(), first, "asking twice in a row gives the same answer");
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn a_system_with_no_such_setting_is_medium() {
        assert_eq!(read(), None);
    }
}
