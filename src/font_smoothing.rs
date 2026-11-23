//! The weight of the window's text on a Mac (`font_smoothing`, b2899, his A1023: «шрифты»).
//!
//! GPUI draws a glyph whose colour is pale with the system's font smoothing on, which widens the stroke by about a fifth (a stem of 1.75 device pixels at 15 points where the font has 1.45,
//! measured; a dark text on a light ground has no widening, so a light look is the font's own weight). It asks the system once, when the first glyph is drawn, whether the person allows it: the
//! answer is the number that the preference `AppleFontSmoothing` has for the app, and the number 0 is no (a string is not read). The setting `antialiased` puts that 0 into the app's OWN
//! preferences, so the Mac's global setting and every other program are untouched, and `system` takes it out again, but only a value that this module put in: a second preference, `MARK`, says
//! so, and a person who ran `defaults write` for the app keeps their own number.
//!
//! It is done before the first window opens, because the answer is read once (a change in Settings is for the next start, and the row says so), and never in a scripted run: a script has a
//! throwaway home, but the preferences of the system are the person's.

use crate::config::FontSmoothing;

/// What is done to the app's preferences at start: put the 0 in, take out what was put in, or leave things as they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg(any(target_os = "macos", test))]
pub(crate) enum Step {
    Put,
    Take,
    Leave,
}

/// The step for the setting, whether the mark of an earlier `Put` is there, and whether smoothing is off for the app already (a number 0 that a person wrote, or one that an earlier `Put` did).
#[cfg(any(target_os = "macos", test))]
pub(crate) fn step(how: FontSmoothing, marked: bool, already_off: bool) -> Step {
    match (how, marked, already_off) {
        (FontSmoothing::Antialiased, _, true) => Step::Leave,
        (FontSmoothing::Antialiased, _, false) => Step::Put,
        (FontSmoothing::System, true, _) => Step::Take,
        (FontSmoothing::System, false, _) => Step::Leave,
    }
}

/// Done once, before the first glyph is drawn. On another system than a Mac it is nothing: its text is not drawn by the Mac's rules.
pub fn apply(how: FontSmoothing) {
    #[cfg(target_os = "macos")]
    mac::apply(how);
    #[cfg(not(target_os = "macos"))]
    let _ = how;
}

#[cfg(target_os = "macos")]
mod mac {
    use super::{Step, step};
    use crate::config::FontSmoothing;
    use core_foundation::base::{CFType, CFTypeRef, TCFType};
    use core_foundation::boolean::CFBoolean;
    use core_foundation::number::CFNumber;
    use core_foundation::string::{CFString, CFStringRef};

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        #[allow(non_upper_case_globals)]
        static kCFPreferencesCurrentApplication: CFStringRef;
        fn CFPreferencesCopyAppValue(key: CFStringRef, application: CFStringRef) -> CFTypeRef;
        fn CFPreferencesSetAppValue(key: CFStringRef, value: CFTypeRef, application: CFStringRef);
    }

    /// The preference that GPUI asks (`gpui-pre-apple`, `font_smoothing_allowed_by_user`).
    const SMOOTHING: &str = "AppleFontSmoothing";
    /// The preference that says the 0 above is ours: true while this module has put it in.
    const MARK: &str = "CursioSetFontSmoothing";

    /// What the app's preferences have for a key, searched as the system searches them for the app (its own, then the global ones): none when there is nothing.
    fn read(key: &str) -> Option<CFType> {
        let key = CFString::new(key);
        // SAFETY: both arguments are live CF strings (the second is the system's own constant); the call follows the copy rule, so a value that comes back is ours and `CFType` lets it go.
        unsafe {
            let raw = CFPreferencesCopyAppValue(key.as_concrete_TypeRef(), kCFPreferencesCurrentApplication);
            (!raw.is_null()).then(|| CFType::wrap_under_create_rule(raw))
        }
    }

    /// Writes a value into the app's OWN preferences, or takes the key out of them with none.
    fn write(key: &str, value: Option<&CFType>) {
        let key = CFString::new(key);
        let raw: CFTypeRef = value.map_or(std::ptr::null(), |value| value.as_CFTypeRef());
        // SAFETY: the key is a live CF string, the value is one that outlives the call or is null (which removes the key), and the application is the system's own constant for this process.
        unsafe { CFPreferencesSetAppValue(key.as_concrete_TypeRef(), raw, kCFPreferencesCurrentApplication) }
    }

    pub fn apply(how: FontSmoothing) {
        let marked = read(MARK).and_then(|value| value.downcast::<CFBoolean>()).is_some_and(bool::from);
        // Only a number 0 turns the smoothing off for GPUI: a string "0" is not read.
        let already_off = read(SMOOTHING).and_then(|value| value.downcast::<CFNumber>()).and_then(|number| number.to_i64()) == Some(0);
        match step(how, marked, already_off) {
            Step::Put => {
                write(SMOOTHING, Some(&CFNumber::from(0i32).as_CFType()));
                write(MARK, Some(&CFBoolean::true_value().as_CFType()));
            }
            Step::Take => {
                write(SMOOTHING, None);
                write(MARK, None);
            }
            Step::Leave => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn antialiased_puts_the_zero_in_unless_smoothing_is_off_for_the_app_already() {
        for marked in [false, true] {
            assert_eq!(step(FontSmoothing::Antialiased, marked, false), Step::Put, "marked {marked}");
            assert_eq!(step(FontSmoothing::Antialiased, marked, true), Step::Leave, "marked {marked}");
        }
    }

    #[test]
    fn system_takes_out_what_this_module_put_in_and_nothing_a_person_wrote() {
        for already_off in [false, true] {
            assert_eq!(step(FontSmoothing::System, true, already_off), Step::Take, "already off {already_off}");
            assert_eq!(step(FontSmoothing::System, false, already_off), Step::Leave, "already off {already_off}");
        }
    }

    #[test]
    fn a_day_of_starts_leaves_the_person_where_they_began() {
        // Antialiased, then back to system: the zero goes in once and comes out once, and a person's own zero is never marked, so it is never taken out.
        let (mut marked, mut off) = (false, false);
        for (how, expect) in [(FontSmoothing::System, Step::Leave), (FontSmoothing::Antialiased, Step::Put), (FontSmoothing::Antialiased, Step::Leave), (FontSmoothing::System, Step::Take), (FontSmoothing::System, Step::Leave)] {
            let did = step(how, marked, off);
            assert_eq!(did, expect, "{how:?}");
            match did {
                Step::Put => (marked, off) = (true, true),
                Step::Take => (marked, off) = (false, false),
                Step::Leave => {}
            }
        }
        assert!(!marked && !off, "back where it began");
        // A person who turned the smoothing off for the app themselves: antialiased changes nothing, and neither does going back to system.
        let (marked, off) = (false, true);
        assert_eq!(step(FontSmoothing::Antialiased, marked, off), Step::Leave);
        assert_eq!(step(FontSmoothing::System, marked, off), Step::Leave);
    }
}
