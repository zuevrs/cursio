//! What lies behind the window on Windows: the material that the system draws behind it, where the window had a solid colour (`research49_win_native_audit`, rows T12 and
//! D28). DWM draws the material, under everything the window paints; the window asks for the one that fits, and paints with an alpha where it should show.
//!
//! - Mica (Windows 11 22H2, build 22621): the wallpaper under a tint, as Settings, Explorer and Windows Terminal have it. Quiet; the system makes it solid while the window is
//!   not the active one.
//! - Acrylic (Windows 10 1809 on, build 17763): the blur of what is behind the window, which the Mac's glass is nearest to. GPUI asks for it with the accent call of
//!   `SetWindowCompositionAttribute`, which is not documented but is what every window of the system's own with a blur has asked with since 2018.
//! - Solid: nothing behind, and the window paints its own ground, as it always did.
//!
//! Which one a window has is a plan from three things, and nothing else (`windows_backdrop`): the build of Windows, whether the system lets a window be see-through
//! (`access`), and the interface style the person asked for. A Mac has no part in it: its glass is the system's own and `macos` puts it behind the window.

use crate::config::InterfaceStyle;
use gpui_kit::WindowBackgroundAppearance;

#[cfg(windows)]
mod win32;

/// The first build of Windows with Mica: Windows 11 22H2. Below it the call that asks is not there and the window would show the desktop itself, so the plan has no Mica for it.
pub const MICA_FROM_BUILD: u32 = 22621;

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
/// contrast theme), Mica for the Classic style and acrylic for the Glass style where the build has them, and Solid where it does not. The system's own apps do the same: Mica
/// is the quiet material of a window, acrylic the one of what is laid over others.
pub fn windows_backdrop(build_number: u32, transparency_on: bool, style: InterfaceStyle) -> Backdrop {
    if !transparency_on {
        return Backdrop::Solid;
    }
    match style {
        InterfaceStyle::Classic if build_number >= MICA_FROM_BUILD => Backdrop::Mica,
        InterfaceStyle::Glass if build_number >= ACRYLIC_FROM_BUILD => Backdrop::Acrylic,
        _ => Backdrop::Solid,
    }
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
        0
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

#[cfg(windows)]
pub use worn::wear;

#[cfg(windows)]
mod worn {
    use super::{Asked, win32};
    use gpui_kit::{Window, WindowBackgroundAppearance};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::sync::Mutex;

    /// What a window was given: its handle, the material, the tone and the tint of the blur.
    type Given = (isize, Asked, bool, [u8; 4]);

    /// What one window was given: its handle, the material, the tone, and the tint of the blur (red, green, blue and alpha).
    type Given = (isize, Asked, bool, [u8; 4]);

    /// What each window was last given, by its handle (the material, the tone, the tint of the blur): the same word again is not said again, since asking DWM for the material
    /// that a window has already makes it draw that material afresh, which is seen as a blink.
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
        {
            let mut worn = WORN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            match worn.iter_mut().find(|(known, ..)| *known == handle) {
                Some(slot) if (slot.1, slot.2, slot.3) == (asked, dark, tint) => return,
                Some(slot) => *slot = (handle, asked, dark, tint),
                None => worn.push((handle, asked, dark, tint)),
            }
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
mod tests {
    use super::*;
    use InterfaceStyle::{Classic, Glass};

    /// Builds that the plan tells apart: before acrylic (Windows 10 1709), the first with it (1809), the last Windows 10 (22H2), the first Windows 11 (21H2), the first with Mica
    /// (22H2) and the newest this was looked at (25H2).
    const BUILDS: [u32; 6] = [16299, 17763, 19045, 22000, 22621, 26200];

    #[test]
    fn the_plan_for_every_build_style_and_state_of_the_system() {
        // (build, Classic, Glass) with the system letting windows be see-through: Mica from 22621 for Classic, acrylic from 17763 for Glass.
        let table = [
            (16299, Backdrop::Solid, Backdrop::Solid),
            (17763, Backdrop::Solid, Backdrop::Acrylic),
            (19045, Backdrop::Solid, Backdrop::Acrylic),
            (22000, Backdrop::Solid, Backdrop::Acrylic),
            (22621, Backdrop::Mica, Backdrop::Acrylic),
            (26200, Backdrop::Mica, Backdrop::Acrylic),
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
    fn the_limits_of_a_build_are_exactly_the_first_build_that_has_the_material() {
        assert_eq!(windows_backdrop(MICA_FROM_BUILD - 1, true, Classic), Backdrop::Solid);
        assert_eq!(windows_backdrop(MICA_FROM_BUILD, true, Classic), Backdrop::Mica);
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
                assert!(matches!(asked, Asked::Solid | Asked::Mica | Asked::Acrylic), "{asked:?}");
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
        // The older key `glass` and the style word both name a style, and the plan goes by the style: a file that says Glass gets the blur and one that says Classic gets Mica
        // (or solid where the build has no Mica), whichever key said it and whichever way the two keys were written.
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
            assert_eq!(windows_backdrop(windows_11, true, style), if glass { Backdrop::Acrylic } else { Backdrop::Mica }, "{text:?} on Windows 11");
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
}
