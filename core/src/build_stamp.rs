//! The number of the build, told to the engine once. The root (`main.rs`) holds it, because only the root is made by the build script that
//! stamps the commit a program was made from (`BUILD`), and says it before anything else runs; the engine reads it here and never from the
//! build script or the environment of the build. A program that was told none says `dev`. What the server says of itself, what a report and
//! a crash file say, and what a Computer is compared by all read this one place.

use std::sync::OnceLock;

static TOLD: OnceLock<&'static str> = OnceLock::new();

/// Tells the build. The first word stands: `main` says it first, and a later one changes nothing, so a number that was read cannot change.
pub fn set(build: &'static str) {
    let _ = TOLD.set(build);
}

/// The build of this program: the commit it was made from, with a short hash of what was changed when the tree was not clean; `dev` when
/// nothing told it.
pub fn build() -> &'static str {
    read(&TOLD)
}

/// The line of `cursio --wire`: the number of the language that a window and a session server speak to each other (`wire::VERSION`), and nothing else. It is a flag of
/// its own and not a second line of `--build`, which a script reads whole (`package.ps1` compares it with the build it made, and a Computer's update takes its last line).
/// The window that updates itself runs it on the build it has put beside the one that runs, and compares it with its own (`win_install::says`): the panes may stay
/// where they are only when the two numbers are the same.
pub fn wire_line() -> String {
    crate::wire::VERSION.to_string()
}

fn read(slot: &OnceLock<&'static str>) -> &'static str {
    slot.get().copied().unwrap_or(UNTOLD)
}

#[cfg(not(test))]
const UNTOLD: &str = "dev";

/// A test is not started by `main`, so it finds the number that the build stamped, as the root's `BUILD` says it (it is this same `env!`): what a
/// test compares with the stamp and what the engine says of itself are one number.
#[cfg(test)]
const UNTOLD: &str = env!("CURSIO_BUILD");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_number_that_was_told_stands_and_a_later_one_changes_nothing() {
        let slot = OnceLock::new();
        assert_eq!(read(&slot), UNTOLD, "nothing told: the number of a program that was not told one");
        let _ = slot.set("abc1234");
        let _ = slot.set("def5678");
        assert_eq!(read(&slot), "abc1234");
    }

    #[test]
    fn the_build_that_a_test_reads_is_the_one_that_was_stamped() {
        assert_eq!(build(), env!("CURSIO_BUILD"));
        assert!(!build().is_empty() && !build().contains(char::is_whitespace), "{}", build());
    }
}
