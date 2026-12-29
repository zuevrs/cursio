//! What kind of program this is, told when it starts and not by a feature of the build. The engine never says which features it was built
//! with (it is the part that a build with no window shares with one that has a window, and a lint, `core_rules`, keeps it so); where its
//! work differs between the two it asks here. The root names the features, and tells the answer once, as the first thing `main` does.
//! A program that was told nothing is the plainest one: no window, no pictures taken without a screen. A test is not started by `main`, so it
//! finds what its own build says it is, which is what the code read before the answer was a question.

use std::sync::OnceLock;

/// The facts of the build that the engine's work depends on while it runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flavour {
    /// The program takes pictures without a screen: the scripted app, the golden check and the shots of the design kit.
    pub offscreen: bool,
    /// The program has a window. One that has none is the session server, which a window on another computer talks to.
    pub window: bool,
}

static TOLD: OnceLock<Flavour> = OnceLock::new();

/// Tells what the program is. The first word stands: `main` says it before anything else runs, and a later one changes nothing, so a flag
/// that was read cannot change under the code that read it.
pub fn set(flavour: Flavour) {
    tell(&TOLD, flavour);
}

fn tell(slot: &OnceLock<Flavour>, flavour: Flavour) {
    let _ = slot.set(flavour);
}

fn asked(slot: &OnceLock<Flavour>) -> Flavour {
    slot.get().copied().unwrap_or_else(untold)
}

/// What a program that was told nothing is.
#[cfg(not(any(test, test_support)))]
fn untold() -> Flavour {
    Flavour::default()
}

/// What a test finds: the build of the test says what it is, as the code that was a feature of the build said it.
#[cfg(any(test, test_support))]
fn untold() -> Flavour {
    Flavour { offscreen: cfg!(feature = "offscreen"), window: cfg!(feature = "gui") }
}

/// Whether the run takes pictures without a screen.
pub fn offscreen() -> bool {
    asked(&TOLD).offscreen
}

/// Whether the program has a window (and is not the session server only).
pub fn has_window() -> bool {
    asked(&TOLD).window
}

/// Whether the run may take what only a test or a scripted run uses: a variable that stands in for the world (a fake load, a pause in the
/// snapshots, the pane that a made-up Mac holds). A test and the scripted app say yes; the app that people run and the session server say no,
/// and read none of it.
pub fn scripted() -> bool {
    cfg!(any(test, test_support)) || offscreen()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_test_that_was_told_nothing_is_what_its_build_is() {
        assert_eq!(asked(&OnceLock::new()).offscreen, cfg!(feature = "offscreen"));
        assert_eq!(asked(&OnceLock::new()).window, cfg!(feature = "gui"));
        assert_eq!(offscreen(), cfg!(feature = "offscreen"), "no test tells the process what it is: only `main` does");
        assert_eq!(has_window(), cfg!(feature = "gui"));
    }

    #[test]
    fn the_first_word_stands_and_a_later_one_changes_nothing() {
        let slot = OnceLock::new();
        tell(&slot, Flavour { offscreen: true, window: true });
        tell(&slot, Flavour { offscreen: false, window: false });
        assert_eq!(asked(&slot), Flavour { offscreen: true, window: true }, "the program said what it is, and a second word does not take that back");
    }

    #[test]
    fn a_program_that_is_not_a_test_and_was_told_nothing_has_no_window_and_takes_no_pictures() {
        assert_eq!(Flavour::default(), Flavour { offscreen: false, window: false });
    }

    #[test]
    fn a_test_may_take_what_only_a_test_or_a_scripted_run_uses() {
        assert!(scripted());
    }
}
