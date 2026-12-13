//! The band of a Thread whose program stopped on its own says the cause that the table of causes has for what the program printed, one row of the table at a time (`NEIGHBOURS`: a text that each
//! row says), and keeps `stopped (exit code N)` for every end that has no cause to say. The sentences are the table's own (`reason_line`): nothing here pins one.

use super::errors_form_tests::NEIGHBOURS;
use super::*;
use crate::i18n::Lang;
use crate::thread_states::ended::{Ended, Why, ended_line, stopped_line};

/// An agent that no servers are named for, so that the sentence of a road that is closed is the table's own.
const WHO: &str = "omp";

fn printed(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|line| line.to_string()).collect()
}

fn stopped(code: i32) -> Ended {
    Ended { code: Some(code), why: Why::Stopped }
}

/// Whether the table has nothing a person can use for `cause`, or says it with the name of the agent already: the end is then left as it was.
fn leaves_the_end(cause: &str) -> bool {
    cause == tr!(errors_form::say::STOPPED) || cause == tr!(words::NO_REASON) || cause.starts_with(WHO)
}

/// Walks the table: every text that a row says is read as the table reads it, and the band either says that cause after the agent's name or, where the table has no use for it, keeps the line of the end.
fn walk_the_table() -> usize {
    let end = stopped(1);
    let plain = ended_line(WHO, Some(1), Why::Stopped);
    let mut said = 0;
    for (stands_for, says, _) in NEIGHBOURS {
        let band = stopped_line(WHO, &end, &printed(&[*says]));
        let cause = reason_line(WHO, says);
        if leaves_the_end(&cause) {
            assert_eq!(band, plain, "{stands_for}: no cause to say, so the end is as it was");
        } else {
            said += 1;
            assert!(band.starts_with(WHO) && band.contains(&cause) && band != plain, "{stands_for}: the band says the cause of the table after the agent's name: {band}");
        }
    }
    said
}

#[test]
fn every_row_of_the_table_of_causes_is_said_in_the_band_of_a_program_that_printed_it() {
    let said = walk_the_table();
    assert!(said >= 10, "most rows of the table have a sentence for the band to say: {said} of {}", NEIGHBOURS.len());
}

#[test]
fn the_cause_is_said_in_the_language_of_the_window_with_the_word_that_the_agent_stopped_in_it() {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let said = walk_the_table();
    assert!(said >= 10, "{said}");
    let band = stopped_line(WHO, &stopped(1), &printed(&["getaddrinfo ENOTFOUND api.example.com"]));
    assert!(!band.contains("stopped"), "the window's language has a row for the sentence: {band}");
}

#[test]
fn an_end_with_nothing_for_the_table_to_say_is_the_line_it_was() {
    let end = stopped(1);
    let plain = ended_line(WHO, Some(1), Why::Stopped);
    for lines in [
        // Nothing printed, words that no row knows, and a word that says nothing.
        printed(&[]),
        printed(&["Error: boom"]),
        printed(&["Error"]),
        // The frames of a stack: a timer that fired is no service that did not answer, and a function called `authenticate` is no sign-in that is missing.
        printed(&["at Timeout._onTimeout (/app/cli.js:10:5)"]),
        printed(&["Error: boom", "at Timeout._onTimeout (/app/cli.js:10:5)", "at process.processTimers (node:internal/timers:519:7)"]),
        printed(&["File \"app.py\", line 3, in authenticate"]),
    ] {
        assert_eq!(stopped_line(WHO, &end, &lines), plain, "{lines:?}");
    }
}

#[test]
fn a_cause_that_is_printed_beside_the_frames_of_a_stack_is_still_said() {
    let said = printed(&["Error: getaddrinfo ENOTFOUND api.example.com", "at GetAddrInfoReqWrap.onlookup [as oncomplete] (node:dns:107:26)"]);
    let bare = printed(&["Error: getaddrinfo ENOTFOUND api.example.com"]);
    assert_ne!(stopped_line(WHO, &stopped(1), &said), ended_line(WHO, Some(1), Why::Stopped));
    assert_eq!(stopped_line(WHO, &stopped(1), &said), stopped_line(WHO, &stopped(1), &bare), "the frames add nothing and take nothing away");
}

#[test]
fn an_end_that_a_signal_explains_or_that_is_no_stop_keeps_its_own_line_whatever_was_printed() {
    let said = printed(&["Error: getaddrinfo ENOTFOUND api.example.com"]);
    // The code that a signal leaves says more than a line that the program printed on its way down.
    for code in [130, 132, 134, 135, 136, 137, 138, 139, 143] {
        assert_eq!(stopped_line(WHO, &stopped(code), &said), ended_line(WHO, Some(code), Why::Stopped), "{code}");
    }
    for why in [Why::NotInstalled, Why::TimedOut, Why::Refused, Why::NotStarted] {
        assert_eq!(stopped_line(WHO, &Ended { code: Some(1), why }, &said), ended_line(WHO, Some(1), why), "{why:?}");
    }
}
