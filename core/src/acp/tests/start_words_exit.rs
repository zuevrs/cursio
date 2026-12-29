//! A program that Windows itself ended (a library it needs was not found, a crash, Ctrl-C) has the system's status for its exit code, and a Thread told it as a bare
//! negative number (`exit code -1073741515`, b2244). Windows says the status in hex and in words; elsewhere, and for a code that a program chose itself, a code is a number.

#[cfg(windows)]
use super::start_words_run::heard_of;
use super::start_words_run::{red_words, told_by};
use super::*;

/// The statuses of the row, as `ExitStatus::code` gives them (the 32 bits as a signed number), and what Windows says of each: six with their names, and one that has none here
/// (a corrupted heap). The table itself, on any system, is held by the test of `win_exit_words`.
fn statuses() -> [(i32, &'static str); 7] {
    [
        (0xC000_0005_u32 as i32, "0xC0000005, access violation"),
        (0xC000_013A_u32 as i32, "0xC000013A, stopped with Ctrl-C"),
        (0xC000_0135_u32 as i32, "0xC0000135, a library it needs was not found"),
        (0xC000_0142_u32 as i32, "0xC0000142, a library it needs did not start"),
        // It said `stack buffer overrun` (b2244), which is the system's name for one of the faults that end a program this way; the words are now what every one of them is (b2228).
        (0xC000_0409_u32 as i32, "0xC0000409, it stopped itself after a fatal error"),
        (0xC000_00FD_u32 as i32, "0xC00000FD, stack overflow"),
        (0xC000_0374_u32 as i32, "0xC0000374"),
    ]
}

/// What a code is said as on this system: the words for the status on Windows, and the number where there are no statuses.
fn said_as(code: i32, windows: &str) -> String {
    if cfg!(windows) { windows.to_string() } else { code.to_string() }
}

#[test]
fn a_thread_whose_agent_was_ended_by_the_system_says_its_status_in_hex_and_words_and_not_a_negative_number() {
    for (code, windows) in statuses() {
        let talk = told_by(vec![Ev::Gone(Some(code))]);
        assert_eq!(red_words(&talk), [format!("the agent ended (exit code {})", said_as(code, windows))], "{code}: {:?}", talk.chat);
    }
}

#[test]
fn the_words_for_an_exit_code_keep_the_number_and_a_program_s_own_code_is_a_number_on_every_system() {
    for (code, windows) in statuses() {
        let words = cli::exit_words(code);
        assert_eq!(words, said_as(code, windows));
        // The band of a Thread reads the code back from the words, whatever follows it.
        assert_eq!(cli::exit_code_of(&format!("{words}); the first it printed was: x")), Some(code), "{words}");
        // The other sites that say an agent's code say it the same way.
        assert_eq!(how_it_ended(Some(code), None), format!("it ended with exit code {words}"));
        let crate::catalogue::State::Failed(failed) = crate::catalogue::state_after(&crate::catalogue::Reply::Ended { code: Some(code), printed: String::new() }, false) else { panic!("a failure") };
        assert_eq!(failed, format!("it ended with exit code {words}"));
    }
    for code in [0, 1, 2, 3, 126, 127, 137, 255, -1, -2, i32::MAX] {
        assert_eq!(cli::exit_words(code), code.to_string(), "a code that a program chose is that number");
        assert_eq!(cli::exit_code_of(&format!("{code})")), Some(code));
    }
}

#[cfg(windows)]
#[test]
fn a_program_that_the_system_could_not_load_is_told_with_its_status_in_words_by_a_real_process() {
    // 0xC0000135: a library that the program needs was not found.
    let heard = heard_of(&["cmd", "/c", "exit /b -1073741515"]);
    assert!(matches!(heard.last(), Some(Ev::Gone(Some(-1073741515)))), "{heard:?}");
    let talk = told_by(heard);
    assert_eq!(red_words(&talk), ["the agent ended (exit code 0xC0000135, a library it needs was not found)"], "{:?}", talk.chat);
}
