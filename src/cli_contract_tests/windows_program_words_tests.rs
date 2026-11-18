//! What a program that Windows finds and will not start is told as. The system's own sentences for two of the ways are written with a place that the system
//! fills in for itself and that the failure of a start does not carry: `%1 is not a valid Win32 application`, and `This version of %1 is not compatible with
//! the version of Windows you're running`. Neither is words for a person, so `io_words` has words of its own for both: one for a file that is no program of
//! this Windows (193) and one for a build for the other kind of CPU (216). Mended to the NEW fact (2026-11-19, the settle of the batch): the words packs gave the two
//! numbers words of their own while this pack told them as one sentence; the pins now hold the two sentences, and that neither has a place the system fills in.

use crate::io_words;
use crate::testkit::scratch::Scratch;

/// A file that has the name of a program and is none: what a download that stopped halfway leaves, or a script that was saved under such a name.
#[test]
fn a_file_with_the_name_of_a_program_that_is_not_one_is_told_in_words_and_with_no_place_left_unfilled() {
    let scratch = Scratch::new("cli-words-bad-program");
    let dir = scratch.create().to_path_buf();
    let broken = dir.join("agent.exe");
    std::fs::write(&broken, "#!/bin/sh\nexit 0\n").unwrap();
    let error = std::process::Command::new(&broken).spawn().expect_err("a file of text is no program");
    // 193 is a file that is no program at all, and 216 one that is taken for a program of the other kind of CPU: which of the two a Windows says of a file of text
    // is its own to say.
    let words = match error.raw_os_error() {
        Some(193) => "it is not a program that Windows can run",
        Some(216) => "it was built for another CPU",
        other => panic!("the answer of the system for it: {error} ({other:?})"),
    };
    let said = io_words::not_started(broken.display(), &error);
    assert_eq!(said, format!("{} did not start: {words}", broken.display()));
}

/// The two answers of the system for a program that cannot be run here, as the system words them: with a place that it never fills in, and in the language of the
/// computer. The test cannot make a program of the other kind of CPU, so it makes the answer.
#[test]
fn the_two_answers_of_the_system_for_a_program_that_cannot_be_run_here_are_told_in_words_and_with_no_place_left_unfilled() {
    for (number, words) in [(193, "it is not a program that Windows can run"), (216, "it was built for another CPU")] {
        let error = std::io::Error::from_raw_os_error(number);
        assert_eq!(io_words::why(&error), words, "{number}");
        let said = io_words::not_started("agent.exe", &error);
        assert!(!said.contains('%') && !said.contains("os error"), "{number}: {said}");
    }
}
