//! The end of a program the agent left running, in words (`b2043`, R28 of the study `research105a_thread_work_rows_vs_all`, sketch 8): `npm run dev  ended after 12m`, `failed after
//! 12m, exit 1` where the program told a code that is not zero, and `stopped` for the one the person stopped. The word `failed` is the only one with an ink (the warning's, never
//! the danger's red: a program that was left running is not the turn's failure), and the line is no text of the Thread: the search does not find it and it is not selected.
//! Pure: no window, no agent.

use super::*;
use crate::chat::Item;
use crate::chat_ui::run_end::{Ink, words};
use crate::running::End;

fn item(name: &str, how: End, secs: u64, exit: Option<i32>) -> Item {
    Item::RunEnded { name: name.into(), how, secs, exit }
}

#[test]
fn a_program_that_ended_says_so_and_how_long_it_had_run_in_the_quiet_ink() {
    let said = words(End::Ended, 720, None);
    assert_eq!((said.verb.as_str(), said.rest.as_str(), said.ink), ("ended", "after 12m", Ink::Dim));
    assert_eq!(words(End::Ended, 42, None).rest, "after 42s", "the one ladder of the window: seconds, minutes, hours");
    assert_eq!(words(End::Ended, 7_300, None).rest, "after 2h");
}

#[test]
fn a_code_that_is_not_zero_makes_it_failed_in_the_warning_ink_and_says_the_code() {
    let said = words(End::Ended, 720, Some(1));
    assert_eq!((said.verb.as_str(), said.rest.as_str(), said.ink), ("failed", "after 12m, exit 1", Ink::Warn));
    assert_eq!(words(End::Ended, 3, Some(137)).rest, "after 3s, exit 137");
    assert_eq!(words(End::Ended, 3, Some(-1)).rest, "after 3s, exit -1", "a negative code is told as it came");
}

#[test]
fn a_code_of_zero_is_no_word_at_all_and_no_code_is_no_word_either() {
    for exit in [Some(0), None] {
        let said = words(End::Ended, 90, exit);
        assert_eq!((said.verb.as_str(), said.rest.as_str(), said.ink), ("ended", "after 1m", Ink::Dim), "{exit:?}");
    }
}

#[test]
fn a_program_the_person_stopped_says_stopped_and_nothing_more_whatever_its_code_was() {
    for exit in [None, Some(0), Some(143)] {
        let said = words(End::Stopped, 720, exit);
        assert_eq!((said.verb.as_str(), said.rest.as_str(), said.ink), ("stopped", "", Ink::Dim), "a stop that ended with a signal's code is not a failure: {exit:?}");
    }
}

#[test]
fn the_line_is_no_text_of_the_thread_the_search_does_not_find_it() {
    let items = vec![
        Item::User { text: "start the server".into(), queued: false, files: Vec::new() },
        Item::Said("It is up.".into()),
        item("npm run dev", End::Ended, 720, Some(1)),
        item("make watch", End::Stopped, 30, None),
    ];
    for query in ["npm run dev", "make watch", "failed", "ended", "stopped", "exit 1", "12m"] {
        assert!(crate::chat_ui::find::matches(&items, query).is_empty(), "`{query}` is said by a line of the window's own, which the search does not read");
    }
    assert_eq!(crate::chat_ui::find::matches(&items, "is up"), [1], "what the agent said is still found");
}
