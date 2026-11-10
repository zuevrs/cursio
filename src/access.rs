//! What the system says of seeing, and what the window does about it. System Settings, Accessibility, Display has three
//! switches that matter to a window: Reduce motion (the library reads it into the app, and `widgets::follow_the_system`
//! follows it), Reduce transparency and Increase contrast (read here). Tern follows all three, and has a word of its own for
//! motion (System, On, Off) that wins over the system's. Cursio does the same:
//!
//! - Reduce transparency turns the `glass` of the window off while it is on (the key stays as the person set it, and the glass
//!   is there again at the next start when the system no longer asks: `glass_shown`, `glass_on`).
//! - Increase contrast makes the strokes firmer: the edge of a box and a divider take more of the text's colour
//!   (`design::edge_step` and `design::line_step`). On Windows the switch is High contrast: `SystemParametersInfo(SPI_GETHIGHCONTRAST)` says it in a flag
//!   word whose first bit is `HCF_HIGHCONTRASTON` (`high_contrast_on`), and the strokes are the same firmer ones; no colour of the system is drawn. High contrast is also
//!   one of the three switches that take the see-through from a Windows window (below).
//! - On Windows "Always show scroll bars" is asked too (`bars_kept`): the bar over a pane's history, which the library shows only while the history moves
//!   or is pointed at, stays shown (`scrollbar_followed`). It is asked at the start and again each time the window comes to the front, as motion is.
//! - `reduce_motion = "auto" | "on" | "off"` (`config::ReduceMotion`) says on or off over what the system asks (`motion_reduced`);
//!   `widgets::follow_the_system` applies it each time it follows the system, and a change of the key in the file is applied
//!   when the window takes the file up.
//!
//! On a Mac, Reduce transparency and Increase contrast are read once, when Cursio starts (`start`): macOS tells no one when a switch is
//! turned, and a window that dressed itself again at each activation would be a second path for the same look. They are for the
//! next start, which REFERENCE.md says.
//!
//! Windows has its own three switches that take the see-through from a window: Transparency effects turned off in Settings, Battery saver, and high contrast. They are read
//! (`windows_says`: from a registry value that Windows keeps, the power status and the system's parameter for high contrast; nothing is ever written) and, unlike a Mac's, they
//! are followed while the window is open: the shell looks at them every second (`Shell::watch_display`) and a change dresses the window again at once, solid when one of them
//! is on and as it was when none is, with no restart (`tell`). High contrast is Increase contrast as well (above), which `windows_says` does not say: `read` asks the system for it
//! beside the three, so the strokes follow it in the same look.
//!
//! A picture that is drawn offscreen, a test, and every system but macOS and Windows read all of them as off, so that a picture or a test
//! never depends on the settings of the PC it ran on. (A script of the offscreen build may be TOLD what the system would say, by
//! `CURSIO_ACCESS`: `read` has it, for the pictures of Reduce transparency and of a firm edge; a test never reads it. The window on Windows can be told the same way, by the words
//! in a file that `CURSIO_ACCESS_FILE` names and that is read at every look, so that the fall to solid and the way back can be seen without turning a switch of the system.)

// Made in every build for Windows, as the reader of High contrast below is, so that each is used there; whether the system is asked at all is the one test in `read`.
#[cfg(windows)]
mod win32;

use crate::config::{ReduceMotion, ScrollbarSetting};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

/// What System Settings says of contrast and transparency at the moment of a reading.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Display {
    /// Increase contrast is on.
    pub increase_contrast: bool,
    /// Reduce transparency is on.
    pub reduce_transparency: bool,
}

/// Asks the system. It says nothing is asked for offscreen, in a test, and on a system that has no such switch. The one exception is a picture
/// that is drawn by a script of the offscreen build, which can be TOLD what the system would say (`display_of_words`, `CURSIO_ACCESS`): the
/// pictures of the style picker under Reduce transparency and of a firm edge are made so. Nothing of the app reads that variable.
pub fn read() -> Display {
    #[cfg(all(target_os = "macos", not(feature = "offscreen")))]
    {
        if !cfg!(test) {
            let (increase_contrast, reduce_transparency) = crate::macos::display_options();
            return Display { increase_contrast, reduce_transparency };
        }
    }
    // Windows says the three switches that take the see-through from a window (`win32`, `windows_says`), and High contrast is Increase contrast to the strokes as well (`build207`
    // c5, G29), which the three do not carry: it is asked apart and joined to them (`windows_with_contrast`). A file that tells a look-only run (`CURSIO_ACCESS_FILE`,
    // `win32::display`) tells all of it, so the system is not asked for High contrast then either.
    #[cfg(windows)]
    {
        if !cfg!(any(test, feature = "offscreen")) {
            let flags = if std::env::var_os("CURSIO_ACCESS_FILE").is_some() { None } else { high_contrast_flags() };
            return windows_with_contrast(win32::display(), flags);
        }
    }
    if cfg!(all(feature = "offscreen", not(test)))
        && let Ok(words) = std::env::var("CURSIO_ACCESS")
    {
        return display_of_words(&words);
    }
    Display::default()
}

/// What the words `reduce-transparency` and `increase-contrast` (in any order, apart by commas or white space, so that a file of them may end with a line break) say of the system;
/// any other word says nothing.
pub fn display_of_words(words: &str) -> Display {
    let said = |word: &str| words.split(|c: char| c == ',' || c.is_whitespace()).any(|said| said == word);
    Display { increase_contrast: said("increase-contrast"), reduce_transparency: said("reduce-transparency") }
}

/// The bit of the flag word of `HIGHCONTRASTW` (`dwFlags`) that says High contrast is on: `HCF_HIGHCONTRASTON`. The other bits say that the feature is
/// available and how its hot key behaves (`HCF_AVAILABLE`, `HCF_HOTKEYACTIVE`, ...), and are set on a PC where it is off.
#[cfg(any(windows, test))]
const HCF_HIGHCONTRASTON: u32 = 0x0000_0001;

/// Whether the flag word that `SystemParametersInfo(SPI_GETHIGHCONTRAST)` gives says that High contrast is on. A function of the word, so that a test says each
/// of them: a laptop with it off answers 126 (available, with the bits of the hot key), which is not on.
#[cfg(any(windows, test))]
fn high_contrast_on(flags: u32) -> bool {
    flags & HCF_HIGHCONTRASTON != 0
}

/// `HIGHCONTRASTW`, the structure that `SystemParametersInfo(SPI_GETHIGHCONTRAST)` fills.
#[cfg(windows)]
#[repr(C)]
struct HighContrast {
    size: u32,
    flags: u32,
    _scheme: *mut u16,
}

/// The flag word of High contrast as Windows has it now. It asks and changes nothing (`SPI_GETHIGHCONTRAST` only reads); `None` where the system gives no
/// answer.
#[cfg(windows)]
fn high_contrast_flags() -> Option<u32> {
    use std::ffi::c_void;
    // The call is declared as `win32` declares it, type for type: one symbol declared twice in two shapes is a lint of its own.
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SystemParametersInfoW(action: u32, size: u32, data: *mut c_void, update: u32) -> i32;
    }
    const SPI_GETHIGHCONTRAST: u32 = 0x0042;
    let size = std::mem::size_of::<HighContrast>() as u32;
    let mut high = HighContrast { size, flags: 0, _scheme: std::ptr::null_mut() };
    // SAFETY: `high` is a `HIGHCONTRASTW` with its size said (`cbSize` and `uiParam`) that stays where it is through the call, which fills it in and keeps no
    // pointer to it; its name of a scheme is null, which asks for none; the update flags are 0, so nothing is written.
    let answered = unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, size, std::ptr::from_mut(&mut high).cast(), 0) };
    (answered != 0).then_some(high.flags)
}

/// What Windows says, from what it keeps: Transparency effects (the value of the person's own key, `None` where Windows has not written one, which is on), Battery saver and high
/// contrast. Any one of the three takes the see-through from a window, so any one is Reduce transparency. Increase contrast is not said here: high contrast is that as well, and
/// `read` asks the system for it apart (`high_contrast_flags`). Only a build for Windows reads the system with it (the offscreen one too: `win32` is built in every
/// Windows build and calls it); every other build has it for the tests alone.
#[cfg(any(windows, test))]
pub fn windows_says(effects: Option<u32>, battery_saver: bool, high_contrast: bool) -> Display {
    Display { increase_contrast: false, reduce_transparency: effects == Some(0) || battery_saver || high_contrast }
}

/// What Windows says at a look: `said` is what the three switches made (`windows_says`), `flags` the flag word of High contrast asked apart for the strokes (`None` where it was not
/// asked or the system gave no answer). High contrast takes the see-through from the window in `said` and firms the strokes here, in the same look; the strokes never lose what `said` has.
#[cfg(any(windows, test))]
fn windows_with_contrast(said: Display, flags: Option<u32>) -> Display {
    Display { increase_contrast: said.increase_contrast || flags.is_some_and(high_contrast_on), ..said }
}

/// Whether the file's word or the system's switch makes the window move less: the file's `on` and `off` win, and `auto` is what
/// the system says.
pub fn motion_reduced(setting: ReduceMotion, system: bool) -> bool {
    match setting {
        ReduceMotion::On => true,
        ReduceMotion::Off => false,
        ReduceMotion::Auto => system,
    }
}

/// Whether the window lets the desktop show through: `glass` is asked for, this build can do it, and the system has not asked
/// for less transparency.
pub fn glass_shown(asked: bool, supported: bool, reduce_transparency: bool) -> bool {
    asked && supported && !reduce_transparency
}

/// `glass_shown` for this build and for the system as it was when Cursio started: what the window really does with `glass`.
pub fn glass_on(asked: bool) -> bool {
    glass_shown(asked, crate::theme::glass_supported(), reduce_transparency())
}

static CONTRAST: AtomicBool = AtomicBool::new(false);
static TRANSPARENCY: AtomicBool = AtomicBool::new(false);
static MOTION: AtomicU8 = AtomicU8::new(0);
static BARS: AtomicBool = AtomicBool::new(false);

/// Whether the system asks for scroll bars that stay: Windows' "Always show scroll bars" (Settings, Accessibility, Visual effects) is on. It is off on a Mac, in a
/// test and in a picture, and until `set_bars` says otherwise (`scrollbar_followed` is what a pane makes of it).
pub fn bars_kept() -> bool {
    BARS.load(Ordering::Relaxed)
}

/// The setting of `[terminal] scrollbar` as the system it runs on has it (`build207` c4, G27): where the system asks for scroll bars that stay (`bars_kept`),
/// `automatic`, which is the library's own way and shows the bar only while the history is moved or pointed at, is `always`. What the person's own word is
/// (`always`, `never`) stays whatever the system says, and a system that hides its bars (the Mac, and Windows by default) leaves every setting as it is. A function
/// of the setting and of the one word of the system, so that a test says each pair.
pub fn scrollbar_followed(setting: ScrollbarSetting, system_keeps_bars: bool) -> ScrollbarSetting {
    match setting {
        ScrollbarSetting::Automatic if system_keeps_bars => ScrollbarSetting::Always,
        setting => setting,
    }
}

/// Takes what the platform says of hiding scroll bars: `auto_hide` is `cx.should_auto_hide_scrollbars()`, which is true unless the person turned
/// "Always show scroll bars" on (Windows reads it from `UISettings.AutoHideScrollBars`, the view of the setting `HKCU\Control Panel\Accessibility\DynamicScrollbars`).
/// A function of that one word, so that a test says each of the two. A test that says false puts it back to true. (Where the app asks: Windows and not a picture,
/// as `read` is; the places that call it are gated so.)
#[cfg(any(all(windows, not(feature = "offscreen")), test))]
pub fn set_bars(auto_hide: bool) {
    BARS.store(!auto_hide, Ordering::Relaxed);
}

/// Whether Increase contrast was on when Cursio started.
pub fn increase_contrast() -> bool {
    CONTRAST.load(Ordering::Relaxed)
}

/// Whether Reduce transparency was on when Cursio started.
pub fn reduce_transparency() -> bool {
    TRANSPARENCY.load(Ordering::Relaxed)
}

/// The system said something else than it did: what it says now is what the window goes by, and the answer is whether that is a change (the caller dresses the window again). The
/// one place that the two switches are written, apart from `start`.
pub fn tell(display: Display) -> bool {
    let contrast = CONTRAST.swap(display.increase_contrast, Ordering::Relaxed);
    let transparency = TRANSPARENCY.swap(display.reduce_transparency, Ordering::Relaxed);
    contrast != display.increase_contrast || transparency != display.reduce_transparency
}

/// Tells a test that Reduce transparency is on or off, as `start` would have found it; a test that does puts it back to off. (Only the tests of the Glass cards ask,
/// and those are not made where there is no Glass: see `settings_ui/window_tests/style_cards.rs`.)
#[cfg(all(test, unix))]
pub fn pretend_reduce_transparency(on: bool) {
    TRANSPARENCY.store(on, Ordering::Relaxed);
}

/// What `reduce_motion` says now.
pub fn motion_setting() -> ReduceMotion {
    match MOTION.load(Ordering::Relaxed) {
        1 => ReduceMotion::On,
        2 => ReduceMotion::Off,
        _ => ReduceMotion::Auto,
    }
}

/// Takes the file's word for motion: the next `widgets::follow_the_system` applies it over what the library read.
pub fn set_motion(setting: ReduceMotion) {
    MOTION.store(
        match setting {
            ReduceMotion::Auto => 0,
            ReduceMotion::On => 1,
            ReduceMotion::Off => 2,
        },
        Ordering::Relaxed,
    );
}

/// Reads what the system says of contrast and transparency, once, when the app starts: before the first theme is made and before
/// the window opens; and takes the file's word for motion.
pub fn start(motion: ReduceMotion) {
    set_motion(motion);
    let display = read();
    CONTRAST.store(display.increase_contrast, Ordering::Relaxed);
    TRANSPARENCY.store(display.reduce_transparency, Ordering::Relaxed);
}

#[cfg(test)]
mod windows_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_on_and_off_win_over_the_system_and_auto_is_the_system() {
        for system in [false, true] {
            assert!(motion_reduced(ReduceMotion::On, system), "on, system {system}");
            assert!(!motion_reduced(ReduceMotion::Off, system), "off, system {system}");
            assert_eq!(motion_reduced(ReduceMotion::Auto, system), system, "auto, system {system}");
        }
    }

    #[test]
    fn a_picture_can_be_told_what_the_system_would_say_and_a_word_it_does_not_know_says_nothing() {
        assert_eq!(display_of_words(""), Display::default());
        assert_eq!(display_of_words("reduce-transparency"), Display { increase_contrast: false, reduce_transparency: true });
        assert_eq!(display_of_words("increase-contrast reduce-transparency"), Display { increase_contrast: true, reduce_transparency: true });
        assert_eq!(display_of_words("increase-contrast,sparkle"), Display { increase_contrast: true, reduce_transparency: false });
        assert_eq!(display_of_words("Reduce-Transparency"), Display::default(), "the words are in lower case");
        // In a test the system is never asked, and no variable is read: a test never depends on the Mac it ran on.
        assert_eq!(read(), Display::default());
    }

    // `build207` c5 (G29): Windows has High contrast for Increase contrast, read from the flag word that `SystemParametersInfo(SPI_GETHIGHCONTRAST)` gives. The reader is
    // a function of the word, and the words are said to it here, so that no test needs the setting of the PC that runs it (and none switches it).
    #[test]
    fn windows_says_high_contrast_is_on_by_the_first_bit_of_its_flag_word_and_no_other_bit_says_so() {
        // `HIGHCONTRASTW.dwFlags`: 0x1 on, 0x2 available, 0x4 hot key active, 0x8 hot key to confirm, 0x10 hot key sound, 0x20 indicator, 0x40 hot key available.
        for (flags, on) in [
            (0x00, false),
            (0x7e, false), // 126: what a laptop with High contrast off answers, the hot key's bits set
            (0x7f, true),
            (0x01, true),
            (0x03, true),
            (0x1000, false),
            (0x1001, true),
            (0xffff_fffe, false),
            (0xffff_ffff, true),
        ] {
            assert_eq!(high_contrast_on(flags), on, "flags {flags:#x}");
        }
    }

    // The two readings of Windows meet in `windows_with_contrast` (`build207` c5 and `build213`): High contrast firms the strokes AND takes the see-through from the window, in one look;
    // the other two switches take only the see-through; a look that was told by a file (no flag word asked) keeps the file's words as they are.
    #[test]
    fn high_contrast_on_windows_firms_the_strokes_and_takes_the_see_through_and_the_other_switches_take_only_the_see_through() {
        let nothing = Display::default();
        let less = Display { increase_contrast: false, reduce_transparency: true };
        let both = Display { increase_contrast: true, reduce_transparency: true };
        let look = |effects: Option<u32>, saver: bool, flags: u32| windows_with_contrast(windows_says(effects, saver, high_contrast_on(flags)), Some(flags));
        // (Transparency effects, Battery saver, the flag word of High contrast: 0x7e is a PC with it off, 0x7f the same with it on) and what the look says.
        for (effects, saver, flags, said) in [
            (None, false, 0x7e, nothing),
            (Some(1), false, 0x7e, nothing),
            (Some(0), false, 0x7e, less),
            (None, true, 0x7e, less),
            (None, false, 0x7f, both),
            (Some(1), false, 0x01, both),
            (Some(0), true, 0x7f, both),
        ] {
            assert_eq!(look(effects, saver, flags), said, "effects {effects:?}, Battery saver {saver}, flags {flags:#x}");
        }
        // Told by a file, or no answer from the system: nothing is added to what the three said (a file's own firm edge stays).
        assert_eq!(windows_with_contrast(less, None), less);
        assert_eq!(windows_with_contrast(both, None), both);
        assert_eq!(windows_with_contrast(nothing, None), nothing);
        assert_eq!(windows_with_contrast(both, Some(0x7e)), both, "what the three said is never taken away");
    }

    // `build207` c4 (G27): the table of what a system that keeps its bars (Windows with "Always show scroll bars") and one that hides them (the Mac, Windows by default)
    // make of each of the three settings. Only `automatic` moves, and only toward `always`.
    #[test]
    fn a_system_that_keeps_its_bars_makes_automatic_the_bar_that_stays_and_the_persons_own_word_is_never_moved() {
        for (setting, keeps, hides) in [
            (ScrollbarSetting::Automatic, ScrollbarSetting::Always, ScrollbarSetting::Automatic),
            (ScrollbarSetting::Always, ScrollbarSetting::Always, ScrollbarSetting::Always),
            (ScrollbarSetting::Never, ScrollbarSetting::Never, ScrollbarSetting::Never),
        ] {
            assert_eq!(scrollbar_followed(setting, true), keeps, "{setting:?}, the system keeps its bars");
            assert_eq!(scrollbar_followed(setting, false), hides, "{setting:?}, the system hides its bars");
        }
    }

    #[cfg(windows)]
    #[test]
    fn the_question_about_high_contrast_is_put_to_windows_in_the_shape_it_answers() {
        // The structure is the system's `HIGHCONTRASTW` (two words and a pointer), or the call answers nothing. What it answers is the PC's own and is not asserted.
        assert_eq!(std::mem::size_of::<HighContrast>(), 8 + std::mem::size_of::<usize>());
        assert!(high_contrast_flags().is_some(), "SystemParametersInfo(SPI_GETHIGHCONTRAST) gave no answer");
    }

    #[test]
    fn reduce_transparency_turns_the_glass_off_and_nothing_else_does() {
        // All eight combinations of: asked for, possible here, the system asks for less transparency.
        for (asked, supported, less, shown) in [
            (true, true, false, true),
            (true, true, true, false),
            (true, false, false, false),
            (true, false, true, false),
            (false, true, false, false),
            (false, true, true, false),
            (false, false, false, false),
            (false, false, true, false),
        ] {
            assert_eq!(glass_shown(asked, supported, less), shown, "asked {asked}, supported {supported}, less transparency {less}");
        }
    }

    #[test]
    fn a_picture_a_test_and_every_run_that_is_not_the_app_read_the_system_as_asking_for_nothing() {
        assert_eq!(read(), Display::default());
        assert!(!increase_contrast() && !reduce_transparency());
        assert_eq!(motion_setting(), ReduceMotion::Auto);
        assert_eq!(glass_on(true), crate::theme::glass_supported(), "with nothing asked of it the system takes nothing from the glass");
    }

    #[test]
    fn increase_contrast_makes_the_edge_and_the_divider_firmer_and_off_is_what_it_always_was() {
        use crate::design;
        assert_eq!(design::edge_step(false), design::EDGE_STEP);
        assert_eq!(design::line_step(false), design::LINE_STEP);
        assert_eq!((design::EDGE_STEP, design::LINE_STEP), (0.07, 0.06), "what it always was");
        assert!(design::edge_step(true) > 3.0 * design::edge_step(false), "an edge of 7 per cent becomes one that the eye cannot miss");
        assert!(design::line_step(true) > 2.0 * design::line_step(false));
        assert!(design::edge_step(true) > design::line_step(true), "an edge is still firmer than a divider");
        assert!(design::edge_step(true) <= 0.5, "and still a stroke, not a fill");
    }
}
