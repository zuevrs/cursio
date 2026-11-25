//! What the system says of its own shortcuts (b3789). System Settings, Keyboard, Keyboard Shortcuts keeps them in the preferences `com.apple.symbolichotkeys`, under the key `AppleSymbolicHotKeys`: a dictionary with
//! an entry for each shortcut that has a switch there. An entry is named by a number, says whether it is on and, when the person has given it other keys, which: `parameters`, three numbers of which the second is
//! the key code and the third the flags of the modifiers. `reserved.rs` names the numbers of the shortcuts it lists and asks here what each one is now, so that a chord that the person switched off is not told as the
//! system's, and one that they moved is told where it stands.
//!
//! The system is only asked, never changed, and through the preferences API that an app already has (no program is started). It is asked when a key is recorded, which is a few times a minute at most, so a change made in
//! System Settings is heard at the next key. A test never asks (it would be a guess at the settings of the machine it runs on): `now` is what the test says (`pretend`), which is nothing, every shortcut as the system
//! ships it, unless the test says otherwise.

use crate::keymap::chord::{Chord, Mods};

/// One entry of the system's list: the shortcut's number, whether it is on, and the key it stands on when the person has given it keys (the key code and the flags of the modifiers).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Switch {
    pub number: u16,
    pub on: bool,
    pub keys: Option<(u16, u32)>,
}

/// The flags of the modifiers in the system's third number (the bits of `NSEvent.ModifierFlags`); the others (caps lock, the numeric pad, the function key) are not part of a chord here.
const SHIFT: u32 = 1 << 17;
const CONTROL: u32 = 1 << 18;
const OPTION: u32 = 1 << 19;
const COMMAND: u32 = 1 << 20;

/// The keys of an ANSI keyboard by the code that the system gives them (`kVK_*`), named as GPUI names a key: a character as itself, the others by word. A code that is not here has no chord.
const KEYS: &[(u16, &str)] = &[
    (0, "a"), (1, "s"), (2, "d"), (3, "f"), (4, "h"), (5, "g"), (6, "z"), (7, "x"), (8, "c"), (9, "v"), (11, "b"), (12, "q"), (13, "w"), (14, "e"), (15, "r"),
    (16, "y"), (17, "t"), (18, "1"), (19, "2"), (20, "3"), (21, "4"), (22, "6"), (23, "5"), (24, "="), (25, "9"), (26, "7"), (27, "-"), (28, "8"), (29, "0"),
    (30, "]"), (31, "o"), (32, "u"), (33, "["), (34, "i"), (35, "p"), (36, "enter"), (37, "l"), (38, "j"), (39, "'"), (40, "k"), (41, ";"), (42, "\\"),
    (43, ","), (44, "/"), (45, "n"), (46, "m"), (47, "."), (48, "tab"), (49, "space"), (50, "`"), (51, "backspace"), (53, "escape"),
    (96, "f5"), (97, "f6"), (98, "f7"), (99, "f3"), (100, "f8"), (101, "f9"), (103, "f11"), (105, "f13"), (106, "f16"), (107, "f14"), (109, "f10"), (111, "f12"),
    (113, "f15"), (115, "home"), (116, "pageup"), (117, "delete"), (118, "f4"), (119, "end"), (120, "f2"), (121, "pagedown"), (122, "f1"),
    (123, "left"), (124, "right"), (125, "down"), (126, "up"),
];

/// The chord that a key code and the flags of the modifiers stand for, as the keymap writes it: none for a key code that has no name here.
pub(crate) fn chord_of(code: u16, flags: u32) -> Option<Chord> {
    let key = KEYS.iter().find(|(known, _)| *known == code)?.1;
    let mods = Mods { ctrl: flags & CONTROL != 0, alt: flags & OPTION != 0, shift: flags & SHIFT != 0, cmd: flags & COMMAND != 0 };
    Some(Chord::new(mods, key))
}

/// What the system says of the shortcuts with these numbers now: an entry for each that its list has, none for one that it says nothing of (that one is as it ships). Nothing where there is no such list: a
/// system that is not a Mac, preferences that were never written, and every test that does not say otherwise.
pub(super) fn now(numbers: &[u16]) -> Vec<Switch> {
    #[cfg(test)]
    {
        let _ = numbers;
        pretend::now()
    }
    #[cfg(all(not(test), target_os = "macos"))]
    {
        mac::read(numbers)
    }
    #[cfg(all(not(test), not(target_os = "macos")))]
    {
        let _ = numbers;
        Vec::new()
    }
}

#[cfg(all(target_os = "macos", not(test)))]
mod mac {
    use super::Switch;
    use core_foundation::array::CFArray;
    use core_foundation::base::{CFType, CFTypeRef, TCFType};
    use core_foundation::boolean::CFBoolean;
    use core_foundation::dictionary::CFDictionary;
    use core_foundation::number::CFNumber;
    use core_foundation::string::{CFString, CFStringRef};
    use std::ffi::c_void;

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFPreferencesCopyAppValue(key: CFStringRef, application: CFStringRef) -> CFTypeRef;
    }

    /// What the preferences of an application keep under a key: none when there is nothing.
    fn preference(key: &str, application: &str) -> Option<CFType> {
        let (key, application) = (CFString::new(key), CFString::new(application));
        // SAFETY: both arguments are live CF strings and the call follows the copy rule, so a value that comes back is ours and `CFType` lets it go.
        unsafe {
            let raw = CFPreferencesCopyAppValue(key.as_concrete_TypeRef(), application.as_concrete_TypeRef());
            (!raw.is_null()).then(|| CFType::wrap_under_create_rule(raw))
        }
    }

    /// What a dictionary has under a text key.
    fn field(dictionary: &CFDictionary, key: &str) -> Option<CFType> {
        let key = CFString::new(key);
        let value = dictionary.find(key.as_concrete_TypeRef() as *const c_void)?;
        // SAFETY: the dictionary holds the value for as long as this call lasts, and the get rule takes a hold of our own on it.
        Some(unsafe { CFType::wrap_under_get_rule(*value as CFTypeRef) })
    }

    fn whole(value: &CFType) -> Option<i64> {
        value.downcast::<CFNumber>()?.to_i64()
    }

    /// Whether an entry is on: the system writes a boolean, and a number is read the same way.
    fn truth(value: &CFType) -> Option<bool> {
        value.downcast::<CFBoolean>().map(bool::from).or_else(|| whole(value).map(|number| number != 0))
    }

    /// The key code and the flags in the `parameters` of an entry: three numbers, of which the first (the character) is not needed.
    fn key_and_flags(parameters: &CFArray) -> Option<(u16, u32)> {
        let at = |index| {
            let item = parameters.get(index)?;
            // SAFETY: the array holds the item for as long as this call lasts, and the get rule takes a hold of our own on it.
            whole(&unsafe { CFType::wrap_under_get_rule(*item as CFTypeRef) })
        };
        Some((u16::try_from(at(1)?).ok()?, u32::try_from(at(2)?).ok()?))
    }

    pub fn read(numbers: &[u16]) -> Vec<Switch> {
        let Some(all) = preference("AppleSymbolicHotKeys", "com.apple.symbolichotkeys").and_then(|all| all.downcast_into::<CFDictionary>()) else {
            return Vec::new();
        };
        numbers
            .iter()
            .filter_map(|&number| {
                let entry = field(&all, &number.to_string())?.downcast_into::<CFDictionary>()?;
                let on = field(&entry, "enabled").and_then(|value| truth(&value)).unwrap_or(true);
                let keys = field(&entry, "value")
                    .and_then(|value| value.downcast_into::<CFDictionary>())
                    .and_then(|value| field(&value, "parameters"))
                    .and_then(|value| value.downcast_into::<CFArray>())
                    .and_then(|parameters| key_and_flags(&parameters));
                Some(Switch { number, on, keys })
            })
            .collect()
    }
}

/// What a test says the system's list is, for as long as it holds the guard. It is the TEST THREAD's, as the motion clock of a test is (`widgets::advance_clock`): a window test runs its window on its own thread,
/// and a test of another kind that runs beside it on another thread neither has the list changed under it nor finds it changed.
#[cfg(test)]
pub(crate) mod pretend {
    use super::Switch;
    use std::cell::RefCell;

    thread_local! {
        static SAID: RefCell<Vec<Switch>> = const { RefCell::new(Vec::new()) };
    }

    pub fn now() -> Vec<Switch> {
        SAID.with(|said| said.borrow().clone())
    }

    /// The list a test wants, given back to nothing when the guard goes, so also when an assertion fails.
    pub struct Says;

    pub fn says(switches: Vec<Switch>) -> Says {
        SAID.with(|said| *said.borrow_mut() = switches);
        Says
    }

    impl Drop for Says {
        fn drop(&mut self) {
            SAID.with(|said| said.borrow_mut().clear());
        }
    }
}
