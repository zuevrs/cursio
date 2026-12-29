//! The press of the sign of Antigravity where the program that it asks is not there, in a test that a system with no `sh` runs too: the tests of `antigravity_ask.rs` that start a
//! stand-in program are for a Unix, so on a PC nothing started `run` in a build for a test. A program that is not there is "not installed" on a PC as on a Mac, and nothing is read or
//! waited for.

use super::*;

#[test]
fn a_program_that_is_not_there_is_not_installed_on_any_system() {
    let scratch = crate::testkit::scratch::Scratch::new("antigravity_ask_not_there");
    // The folder is not there either: a Unix says `No such file or directory` (2) for it, and Windows `The system cannot find the path specified` (3), and Rust reads both as `NotFound`.
    let missing = asking(scratch.create().join("no-such-folder").join("agy"));
    assert_eq!(run(&missing, crate::testkit::slack_for(Duration::from_secs(20)), 0), Err(Failure::NotInstalled));
}
