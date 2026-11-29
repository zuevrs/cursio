//! What lies behind the window on Windows: the material that the system draws behind it, where the window had a solid colour (`research49_win_native_audit`, rows T12 and
//! D28). DWM draws the material, under everything the window paints; the window asks for the one that fits, and paints with an alpha where it should show.
//!
//! - Mica (Windows 11 22H2, build 22621): the wallpaper under a tint, as Settings, Explorer and Windows Terminal have it. Quiet; the system makes it solid while the window is
//!   not the active one. The plan does not ask for it: the Classic look lays its own solid ground over the whole window (`glass::sees_through`), so a Mica behind it would be
//!   paid for and drawn only where the ground does not reach. It is asked for to be looked at (`forced`).
//! - Acrylic (Windows 10 1809 on, build 17763): the blur of what is behind the window, which the Mac's glass is nearest to. GPUI asks for it with the accent call of
//!   `SetWindowCompositionAttribute`, which is not documented but is what every window of the system's own with a blur has asked with since 2018.
//! - Solid: nothing behind, and the window paints its own ground, as it always did. It is what the Classic look is asked for, on every build.
//!
//! Which one a window has is a plan from three things, and nothing else (`windows_backdrop`): the build of Windows, whether the system lets a window be see-through
//! (`access`), and the interface style the person asked for. A Mac has no part in it: its glass is the system's own and `macos` puts it behind the window.

use crate::config::InterfaceStyle;
use gpui_kit::WindowBackgroundAppearance;

#[cfg(windows)]
mod win32;

/// The first build of Windows that GPUI gives a blur to: Windows 10 1809. The accent call is older (1803), but GPUI does nothing below this build, and a window that asks for
/// a blur that is not made shows the desktop through it, so the plan does not ask there.
pub const ACRYLIC_FROM_BUILD: u32 = 17763;

/// What lies behind the window, as the theme and the window both read it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Backdrop {
    /// Nothing: the window paints its own ground.
    #[default]
    Solid,
    /// The system's Mica.
    Mica,
    /// The blur of what is behind the window.
    Acrylic,
}

/// Which backdrop a window has on Windows: Solid whenever the system lets nothing be see-through (`transparency_on` is false: Transparency effects off, Battery saver, a
/// contrast theme), acrylic for the Glass style where the build has it, and Solid for the Classic style and where the build has not. The Classic look covers what is behind it
/// with its own solid ground (`glass::sees_through`), so the system is asked to draw nothing there, on any build.
pub fn windows_backdrop(build_number: u32, transparency_on: bool, style: InterfaceStyle) -> Backdrop {
    if transparency_on && style.is_glass() && build_number >= ACRYLIC_FROM_BUILD { Backdrop::Acrylic } else { Backdrop::Solid }
}

/// What the platform is asked for. The plan asks for the first three only; the other two are for LOOKING at what each material does to the window, one by one
/// (`forced`): the tabbed Mica, which the system keeps for a window of tabs, and the acrylic that DWM itself documents (build 22621 on), where the plan's acrylic is the
/// accent call that GPUI has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Solid,
    Mica,
    Acrylic,
    MicaAlt,
    SystemAcrylic,
}

impl Asked {
    /// What the plan's backdrop is asked as.
    pub fn of(backdrop: Backdrop) -> Asked {
        match backdrop {
            Backdrop::Solid => Asked::Solid,
            Backdrop::Mica => Asked::Mica,
            Backdrop::Acrylic => Asked::Acrylic,
        }
    }

    /// The backdrop that the theme and the ground of the window are made for.
    pub fn backdrop(self) -> Backdrop {
        match self {
            Asked::Solid => Backdrop::Solid,
            Asked::Mica | Asked::MicaAlt => Backdrop::Mica,
            Asked::Acrylic | Asked::SystemAcrylic => Backdrop::Acrylic,
        }
    }

    /// The word the environment has for it (`CURSIO_BACKDROP`) and the window's log says it by.
    pub fn word(self) -> &'static str {
        match self {
            Asked::Solid => "solid",
            Asked::Mica => "mica",
            Asked::Acrylic => "acrylic",
            Asked::MicaAlt => "mica-alt",
            Asked::SystemAcrylic => "system-acrylic",
        }
    }

    /// The material a word names; none for a word that names none.
    pub fn of_word(word: &str) -> Option<Asked> {
        [Asked::Solid, Asked::Mica, Asked::Acrylic, Asked::MicaAlt, Asked::SystemAcrylic].into_iter().find(|asked| asked.word() == word)
    }

    /// What GPUI is told, so that its renderer clears the window to nothing (the material shows through) or to white (the window is solid). A material that GPUI has no word for
    /// goes as the nearest it has, and the window's own call sets what that one does not (`wear`).
    pub fn appearance(self) -> WindowBackgroundAppearance {
        match self {
            Asked::Solid => WindowBackgroundAppearance::Opaque,
            Asked::Mica | Asked::SystemAcrylic => WindowBackgroundAppearance::MicaBackdrop,
            Asked::MicaAlt => WindowBackgroundAppearance::MicaAltBackdrop,
            Asked::Acrylic => WindowBackgroundAppearance::Blurred,
        }
    }
}

/// The material that the environment asks for over the plan's (`CURSIO_BACKDROP`: `solid`, `mica`, `acrylic`, `mica-alt` or `system-acrylic`), for trying one by one what each
/// does to the window, in either style. None when it names nothing.
pub fn forced() -> Option<Asked> {
    std::env::var("CURSIO_BACKDROP").ok().and_then(|word| Asked::of_word(word.trim()))
}

/// The build of Windows this runs on; 0 anywhere else, which no plan gives a backdrop to, and in a test, which never asks the system what it is (the tests of the window are the
/// same on every system: the plan itself takes the build as an argument).
pub fn build_number() -> u32 {
    #[cfg(all(windows, not(test)))]
    {
        win32::build_number()
    }
    #[cfg(not(all(windows, not(test))))]
    {
        // A scripted run that asks to be a Windows window (`caption::scripted_windows`) is the build that the pictures of that window are compared with: Windows 11 24H2.
        if crate::caption::scripted_windows() { 26200 } else { 0 }
    }
}

/// Whether this is a Windows that can blur what is behind a window, which is what the Glass look is worn on there: the plan gives the Glass style acrylic from this build on. False
/// anywhere else (a Mac has its own glass, `theme::glass_supported`) and in a test.
pub fn glass_here() -> bool {
    build_number() >= ACRYLIC_FROM_BUILD
}

/// What a window of this style is asked for now: the plan, from this build and from what the system says (`access`); or what the environment forces, unless the system has
/// asked for no see-through windows, which nothing overrides.
pub fn chosen(style: InterfaceStyle) -> Asked {
    let transparency_on = !crate::access::reduce_transparency();
    match forced() {
        Some(word) if transparency_on => word,
        _ => Asked::of(windows_backdrop(build_number(), transparency_on, style)),
    }
}

// The list of what windows were given is Windows' own; a test takes it too, on every system, so that the rule that keeps it short (`note_worn`) runs where this is built.
// This type and the two items after it (`MOST_WORN`, `note_worn`) are cut in the same way.
/// What a window was given: its handle, the material, the tone and the tint of the blur.
#[cfg(any(windows, test))]
type Given = (isize, Asked, bool, [u8; 4]);

/// How many windows the list of what each was given holds: the newest 64. Nothing tells the list that a window was closed, so it kept a line for every window that was ever
/// opened for as long as the program ran (`b1612`). 64 is more windows than a person has open at once, and a window that is asked again, which is what a live one is, goes to
/// the end of the list and is the last to go.
#[cfg(any(windows, test))]
const MOST_WORN: usize = 64;

/// Notes in `worn`, the list of what each window was last given (the window asked last at the end), that the window `handle` is given `asked`, `dark` and `tint` now, and says whether
/// it wore exactly that already, in which case it is not given again: asking the system for the material that a window has already makes it draw that material afresh, which is seen
/// as a blink. A window that is not in the list is said to wear nothing. Only the newest `MOST_WORN` windows are held: the one that was asked longest ago goes when another comes.
/// It takes nothing of Windows, so that its rule runs and is tested on every system; the call that needs Windows is `worn::wear`.
#[cfg(any(windows, test))]
fn note_worn(worn: &mut Vec<Given>, handle: isize, asked: Asked, dark: bool, tint: [u8; 4]) -> bool {
    let given = (handle, asked, dark, tint);
    let already = worn.iter().position(|(known, ..)| *known == handle).map(|at| worn.remove(at)) == Some(given);
    worn.push(given);
    let extra = worn.len().saturating_sub(MOST_WORN);
    worn.drain(..extra);
    already
}

#[cfg(windows)]
pub use worn::wear;

#[cfg(windows)]
mod worn {
    use super::{Asked, Given, note_worn, win32};
    use gpui_kit::{Window, WindowBackgroundAppearance};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::sync::Mutex;

    /// What each window was last given, by its handle (the material, the tone, the tint of the blur), the newest `MOST_WORN` windows: the same word again is not said again,
    /// since asking DWM for the material that a window has already makes it draw that material afresh, which is seen as a blink.
    static WORN: Mutex<Vec<Given>> = Mutex::new(Vec::new());

    /// The window's own handle, as the system has it.
    fn handle_of(window: &Window) -> Option<isize> {
        match HasWindowHandle::window_handle(window).ok()?.as_raw() {
            RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
            _ => None,
        }
    }

    /// Gives the window the material, the tone and, for the blur, the tint (`dark`: Mica and the line round the window take their tone from it, and GPUI sets it from the
    /// SYSTEM's light or dark, which is not the look the window is in; `tint`: red, green, blue and alpha as the theme has it, which is laid over the blur by the system and not
    /// by the window), and says in the window's log what the system answered. GPUI is told first, so that its renderer clears to nothing where the material should show;
    /// its own call for the material is then followed by the window's, which sets what GPUI's call does not (the old accent is dropped before a material of DWM is asked for,
    /// and the material of DWM before the accent).
    pub fn wear(window: &mut Window, asked: Asked, dark: bool, tint: [f32; 4]) {
        let Some(handle) = handle_of(window) else { return };
        let tint = tint.map(|part| (part.clamp(0.0, 1.0) * 255.0).round() as u8);
        if note_worn(&mut WORN.lock().unwrap_or_else(|poisoned| poisoned.into_inner()), handle, asked, dark, tint) {
            return;
        }
        if asked != Asked::Solid {
            window.set_background_appearance(WindowBackgroundAppearance::Opaque);
        }
        window.set_background_appearance(asked.appearance());
        let type_asked = match asked {
            Asked::Solid | Asked::Acrylic => win32::BACKDROP_NONE,
            Asked::Mica => win32::BACKDROP_MICA,
            Asked::MicaAlt => win32::BACKDROP_MICA_ALT,
            Asked::SystemAcrylic => win32::BACKDROP_ACRYLIC,
        };
        // For looking only: `CURSIO_BACKDROP_TONE` is `system` to leave the tone as GPUI set it, `light` or `dark` to force one; `CURSIO_BACKDROP_TINT` is the tint of the blur as
        // six or eight hex digits (red, green, blue, and the alpha).
        let tone = match std::env::var("CURSIO_BACKDROP_TONE").as_deref() {
            Ok("system") => None,
            Ok("light") => Some(false),
            Ok("dark") => Some(true),
            _ => Some(dark),
        };
        let tint = std::env::var("CURSIO_BACKDROP_TINT").ok().and_then(|hex| u32::from_str_radix(hex.trim(), 16).ok().map(|number| (number, hex.trim().len()))).map_or(tint, |(number, digits)| {
            let number = if digits <= 6 { number << 8 | 0xff } else { number };
            [(number >> 24) as u8, (number >> 16) as u8, (number >> 8) as u8, number as u8]
        });
        let tinted = asked == Asked::Acrylic && win32::tint_acrylic(handle, tint);
        let dark_answer = tone.map_or(0, |tone| win32::set(handle, win32::DARK_MODE, u32::from(tone)));
        let type_answer = win32::set(handle, win32::SYSTEM_BACKDROP_TYPE, type_asked);
        let said = |read: Option<u32>| read.map_or_else(|| "not there".to_string(), |value| value.to_string());
        crate::window_log::note(&format!(
            "backdrop: asked {} (type {type_asked}, answer {type_answer:#x}), dark {} (answer {dark_answer:#x}), blur tint {} ({}); the system has type {}, dark {}; Windows build {}",
            asked.word(),
            u32::from(dark),
            tint.map(|part| format!("{part:02x}")).concat(),
            if tinted { "laid" } else { "not asked" },
            said(win32::get(handle, win32::SYSTEM_BACKDROP_TYPE)),
            said(win32::get(handle, win32::DARK_MODE)),
            win32::build_number(),
        ));
    }
}
#[cfg(test)]
mod classic_solid_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use InterfaceStyle::{Classic, Glass};

    /// Builds that the plan tells apart: before acrylic (Windows 10 1709), the first with it (1809), the last Windows 10 (22H2), the first Windows 11 (21H2), the first with Mica
    /// (22H2) and the newest this was looked at (25H2).
    const BUILDS: [u32; 6] = [16299, 17763, 19045, 22000, 22621, 26200];

    #[test]
    fn the_plan_for_every_build_style_and_state_of_the_system() {
        // (build, Classic, Glass) with the system letting windows be see-through: nothing for Classic on any build, acrylic from 17763 for Glass. Mended to the new fact: Classic was
        // Mica from 22621, and it covers what is behind it with its own ground (`classic_solid_tests`).
        let table = [
            (16299, Backdrop::Solid, Backdrop::Solid),
            (17763, Backdrop::Solid, Backdrop::Acrylic),
            (19045, Backdrop::Solid, Backdrop::Acrylic),
            (22000, Backdrop::Solid, Backdrop::Acrylic),
            (22621, Backdrop::Solid, Backdrop::Acrylic),
            (26200, Backdrop::Solid, Backdrop::Acrylic),
        ];
        for (build, classic, glass) in table {
            assert_eq!(windows_backdrop(build, true, Classic), classic, "build {build}, Classic");
            assert_eq!(windows_backdrop(build, true, Glass), glass, "build {build}, Glass");
        }
    }

    #[test]
    fn a_system_that_lets_nothing_be_see_through_gets_a_solid_window_on_every_build_and_in_either_style() {
        for build in BUILDS.into_iter().chain([0, u32::MAX]) {
            for style in InterfaceStyle::ALL {
                assert_eq!(windows_backdrop(build, false, style), Backdrop::Solid, "build {build}, {style:?}");
            }
        }
    }

    #[test]
    fn the_limit_of_a_build_is_exactly_the_first_build_that_has_the_blur() {
        // Mended to the new fact: Mica was the other limit (22621), and the plan asks for no Mica now.
        assert_eq!(windows_backdrop(ACRYLIC_FROM_BUILD - 1, true, Glass), Backdrop::Solid);
        assert_eq!(windows_backdrop(ACRYLIC_FROM_BUILD, true, Glass), Backdrop::Acrylic);
        // A build that is not known has no material: nothing is asked of a system that did not say what it is.
        assert_eq!(windows_backdrop(0, true, Classic), Backdrop::Solid);
        assert_eq!(windows_backdrop(0, true, Glass), Backdrop::Solid);
    }

    #[test]
    fn the_plan_never_asks_for_a_material_that_only_looking_asks_for() {
        for build in BUILDS {
            for style in InterfaceStyle::ALL {
                let asked = Asked::of(windows_backdrop(build, true, style));
                // Mended to the new fact: Mica was allowed here for the Classic look, and the plan asks it of nobody now.
                assert!(matches!(asked, Asked::Solid | Asked::Acrylic), "{asked:?}");
                assert_eq!(asked.backdrop(), windows_backdrop(build, true, style));
            }
        }
    }

    #[test]
    fn the_words_of_the_environment_name_each_material_and_nothing_else() {
        for asked in [Asked::Solid, Asked::Mica, Asked::Acrylic, Asked::MicaAlt, Asked::SystemAcrylic] {
            assert_eq!(Asked::of_word(asked.word()), Some(asked), "{asked:?}");
        }
        for word in ["", "Mica", "glass", "blur", "mica alt"] {
            assert_eq!(Asked::of_word(word), None, "{word:?}");
        }
    }

    #[test]
    fn a_window_that_is_see_through_is_cleared_to_nothing_and_a_solid_one_to_white() {
        for asked in [Asked::Mica, Asked::MicaAlt, Asked::Acrylic, Asked::SystemAcrylic] {
            assert_ne!(asked.appearance(), WindowBackgroundAppearance::Opaque, "{asked:?}");
        }
        assert_eq!(Asked::Solid.appearance(), WindowBackgroundAppearance::Opaque);
    }

    #[test]
    fn a_persons_own_keys_keep_their_meaning_for_the_material_in_either_direction() {
        // The older key `glass` and the style word both name a style, and the plan goes by the style: a file that says Glass gets the blur (where the build has it) and one that says
        // Classic gets nothing behind it, whichever key said it and whichever way the two keys were written.
        use crate::config::Config;
        let (windows_11, windows_10) = (26200, 19045);
        for (text, glass) in [
            ("", false),
            ("glass = true\n", true),
            ("glass = false\n", false),
            ("interface_style = \"glass\"\n", true),
            ("interface_style = \"classic\"\n", false),
            ("interface_style = \"glass\"\nglass = false\n", true),
            ("interface_style = \"classic\"\nglass = true\n", false),
        ] {
            let style = Config::parse(text).unwrap().interface_style;
            assert_eq!(style.is_glass(), glass, "{text:?}");
            // Mended to the new fact: Classic was Mica on Windows 11, and is Solid now.
            assert_eq!(windows_backdrop(windows_11, true, style), if glass { Backdrop::Acrylic } else { Backdrop::Solid }, "{text:?} on Windows 11");
            assert_eq!(windows_backdrop(windows_10, true, style), if glass { Backdrop::Acrylic } else { Backdrop::Solid }, "{text:?} on Windows 10");
            assert_eq!(windows_backdrop(windows_11, false, style), Backdrop::Solid, "{text:?} with the system's see-through off");
        }
    }

    #[test]
    fn a_test_never_asks_the_system_what_it_is_so_every_style_is_solid_in_one() {
        assert_eq!(build_number(), 0);
        for style in InterfaceStyle::ALL {
            assert_eq!(windows_backdrop(build_number(), true, style), Backdrop::Solid);
        }
    }

    #[test]
    fn the_list_of_what_windows_were_given_says_the_same_word_again_and_holds_the_newest_64_windows() {
        let tint = [0, 0, 0, 0];
        let mut worn: Vec<Given> = Vec::new();
        assert!(!note_worn(&mut worn, 1, Asked::Mica, true, tint), "a window that was never asked wears nothing yet");
        assert!(note_worn(&mut worn, 1, Asked::Mica, true, tint), "the same word again is not said again");
        assert!(!note_worn(&mut worn, 1, Asked::Mica, false, tint), "another tone is");
        assert!(!note_worn(&mut worn, 1, Asked::Acrylic, false, tint), "another material is");
        assert!(!note_worn(&mut worn, 1, Asked::Acrylic, false, [1, 2, 3, 4]), "another tint is");
        assert!(note_worn(&mut worn, 1, Asked::Acrylic, false, [1, 2, 3, 4]));
        assert_eq!(worn.len(), 1, "one window, one line");
        // A thousand windows that were opened and closed: the newest 64 are held, the newest at the end.
        for handle in 2..=1_000 {
            assert!(!note_worn(&mut worn, handle, Asked::Acrylic, true, tint), "window {handle} is new");
        }
        assert_eq!(worn.len(), MOST_WORN);
        assert_eq!(worn.first().map(|given| given.0), Some(1_000 - MOST_WORN as isize + 1));
        assert_eq!(worn.last().map(|given| given.0), Some(1_000));
        assert!(note_worn(&mut worn, 1_000, Asked::Acrylic, true, tint), "a window that is held still wears what it was given");
        assert!(!note_worn(&mut worn, 1, Asked::Acrylic, false, [1, 2, 3, 4]), "the first window went long ago: it is told again, and a blink is the most that costs");
        assert_eq!(worn.len(), MOST_WORN);
    }

    #[test]
    fn a_window_that_is_asked_again_is_the_last_to_go_from_the_list() {
        let tint = [9, 9, 9, 255];
        let mut worn: Vec<Given> = Vec::new();
        for handle in 1..=MOST_WORN as isize {
            note_worn(&mut worn, handle, Asked::Mica, true, tint);
        }
        // Window 1 is the oldest; it is asked again, and so window 2 is.
        assert!(note_worn(&mut worn, 1, Asked::Mica, true, tint));
        note_worn(&mut worn, 100, Asked::Mica, true, tint);
        assert!(note_worn(&mut worn, 1, Asked::Mica, true, tint), "the window that was asked again is held");
        assert!(!note_worn(&mut worn, 2, Asked::Mica, true, tint), "the one that was not is the one that went");
    }
}
