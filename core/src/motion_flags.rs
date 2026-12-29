//! The flags that decide whether the window moves, and the clock of a run that takes pictures to keep: whether the system was asked for
//! less motion, whether a picture is being laid out to stand still, what `CURSIO_MOTION` says, and whether the run is a golden or a
//! design-kit one. None of it draws, and the engine reads some of it (the zone and the day of the meters and of the sessions are fixed
//! when pictures are taken), so it lives in the engine; `widgets` says the same names again for the window's callers.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether the system was asked for less motion ("Reduce motion", under Accessibility, Display).
static ASKED_FOR_LESS: AtomicBool = AtomicBool::new(false);

/// How `CURSIO_MOTION` asks the window to move in a scripted run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionMode {
    /// Motion is off in a scripted run (`CURSIO_MOTION` unset, empty, or `"0"`).
    Off,
    /// Motion runs on wall-clock `Instant::now()` (`CURSIO_MOTION=1`).
    Wall,
    /// Motion runs on the virtual clock advanced by `tick` (`CURSIO_MOTION=step`).
    Step,
}

/// Parses `CURSIO_MOTION` into a [`MotionMode`].
pub fn parse_motion_mode(var: Option<&str>) -> MotionMode {
    match var.map(str::trim) {
        Some("step") => MotionMode::Step,
        Some(s) if !s.is_empty() && s != "0" && !s.eq_ignore_ascii_case("false") && !s.eq_ignore_ascii_case("no") && !s.eq_ignore_ascii_case("off") => {
            MotionMode::Wall
        }
        _ => MotionMode::Off,
    }
}

/// Takes in what the system said of motion (`widgets::follow_the_system` reads it from the library and says it here).
pub fn ask_for_less(reduced: bool) {
    ASKED_FOR_LESS.store(reduced, Ordering::Relaxed);
}

/// Whether what comes up on the screen moves as it does. It does not for someone who asked the system for less
/// motion. A scripted run takes its pictures a moment after, and wants them of how things end up, so there it
/// does not either, unless `CURSIO_MOTION` is set (`1` or `step`) to see the motion itself.
pub fn moves() -> bool {
    shown_in_this_run() && !ASKED_FOR_LESS.load(Ordering::Relaxed) && !held_still()
}

/// Whether what comes up may FADE, which is more than `moves()` says (b3406): for someone who asked for less motion the window keeps its fades and takes away what travels (Cursor's rule for
/// reduced motion keeps opacity and drops position), so a card comes up clear and does not rise, and a busy mark pulses slowly where it stands (`quiet`). It is false where `moves()` is false for
/// another cause: a picture that is kept still (`still`) and a run that shows no motion (a scripted one, unless `CURSIO_MOTION` is set).
pub fn fades() -> bool {
    shown_in_this_run() && !held_still()
}

/// Whether this run shows motion at all (`CURSIO_SCRIPT`, `CURSIO_MOTION`), whatever the person asked for.
fn shown_in_this_run() -> bool {
    static SHOWN: OnceLock<bool> = OnceLock::new();
    *SHOWN.get_or_init(|| {
        let scripted = std::env::var_os("CURSIO_SCRIPT").is_some();
        let mode = parse_motion_mode(std::env::var("CURSIO_MOTION").ok().as_deref());
        shows_motion(scripted, mode != MotionMode::Off)
    })
}

/// Whether what is laid out and painted now is a picture that is kept still (`still`).
fn held_still() -> bool {
    HELD_STILL.with(std::cell::Cell::get)
}

std::thread_local! {
    /// Whether what is being laid out and painted now is a picture that is kept still (`still`): `moves()` says no for it. A window is one thread.
    static HELD_STILL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Runs `f` as the layout or the painting of a picture that is kept still, such as the Thread that stands under the card of a switch (`workspace::switch_picture`): in it
/// `moves()` is false, so what would turn, pulse or glide stands as it ends and none of it asks for another frame. What was begun before stays as it is.
pub fn still<R>(f: impl FnOnce() -> R) -> R {
    struct Back(bool);
    impl Drop for Back {
        fn drop(&mut self) {
            HELD_STILL.with(|still| still.set(self.0));
        }
    }
    let _back = Back(HELD_STILL.with(|still| still.replace(true)));
    f()
}

/// Whether the run is stepping the motion clock by hand (`CURSIO_MOTION=step`).
pub fn step_mode() -> bool {
    static STEP: OnceLock<bool> = OnceLock::new();
    *STEP.get_or_init(|| parse_motion_mode(std::env::var("CURSIO_MOTION").ok().as_deref()) == MotionMode::Step)
}

/// Puts the process's flag for "the system was asked for less motion" back to where a process starts, which is what a window test that does not
/// ask for anything finds (the hop of a tab, the glide of a split). The flag outlives the app of the test that turned it, so a test that turns
/// it calls this when it ends, well or not, while it still holds the window lock.
#[cfg(any(test, test_support))]
pub fn forget_the_ask_for_less_in_test() {
    ASKED_FOR_LESS.store(false, Ordering::Relaxed);
}

/// Whether the process's flag for "the system was asked for less motion" is turned. `probe::lock_window` reads it when a window test takes the lock
/// and again when the test lets it go, so that the test that LEAVES the flag turned is the one that fails (b667); a test reads it to say what it found.
#[cfg(any(test, test_support))]
pub fn asked_for_less_in_test() -> bool {
    ASKED_FOR_LESS.load(Ordering::Relaxed)
}

/// Whether a run shows motion at all: a scripted one does not, unless it was asked to.
fn shows_motion(scripted: bool, wanted: bool) -> bool {
    !scripted || wanted
}

/// Whether the current offscreen run is taking deterministic golden or ui-kit pictures. A program that does not take pictures without a screen
/// (`flavour`) is never one, whatever its environment says.
pub fn deterministic_clock() -> bool {
    static DET: OnceLock<bool> = OnceLock::new();
    *DET.get_or_init(|| {
        is_deterministic(crate::flavour::offscreen(), step_mode(), std::env::var_os("CURSIO_GOLDEN").as_deref(), std::env::var_os("PATH").as_deref())
    })
}

/// What `deterministic_clock` makes of the facts: a run that takes pictures without a screen and steps the clock by hand, or was told it is a
/// golden check (`CURSIO_GOLDEN`, any word but empty and `0`), or has the design kit's folder in its `PATH`.
fn is_deterministic(offscreen: bool, step: bool, golden: Option<&std::ffi::OsStr>, path: Option<&std::ffi::OsStr>) -> bool {
    offscreen && (step || golden.is_some_and(|word| !word.is_empty() && word != "0") || path.is_some_and(|path| path.to_string_lossy().contains("ui-kit/")))
}

#[cfg(test)]
mod tests;
