//! Which rows the menu of a computer's heading has (`b3339`): a function of how the computer stands, whether its link is up and quiet, and whether ssh has to ask a person
//! something. No window, no frame; the menu in a window is `computer_menu_window_tests.rs`.

use super::computer_menu::{ComputerRow::*, asks_by_hand, computer_rows};
use crate::machines::Status;

#[test]
fn a_computer_that_answers_has_no_try_again_and_one_that_does_not_has_it() {
    // Up and answering, or being reached just now: nothing to try again.
    assert_eq!(computer_rows(Status::Ready, false, false), [Edit, Disconnect, Remove]);
    assert_eq!(computer_rows(Status::Connecting, false, false), [Edit, Disconnect, Remove]);
    // Up and not answering: the chip's `Retry now`. Dropped and picked up again: its `Reconnect now`. Waiting for a person, or never reached: `Try again`.
    assert_eq!(computer_rows(Status::Ready, true, false), [Again, Edit, Disconnect, Remove]);
    assert_eq!(computer_rows(Status::Reconnecting(2), false, false), [Again, Edit, Disconnect, Remove]);
    assert_eq!(computer_rows(Status::Stuck("host key changed"), false, false), [Again, Edit, Disconnect, Remove]);
    assert_eq!(computer_rows(Status::Failed, false, false), [Again, Edit, Disconnect, Remove]);
}

#[test]
fn the_ssh_line_is_offered_only_where_ssh_has_to_ask_and_the_computer_is_down() {
    assert_eq!(computer_rows(Status::Failed, false, true), [Again, SetUp, Edit, Disconnect, Remove]);
    assert_eq!(computer_rows(Status::Stuck("needs a login"), false, true), [Again, SetUp, Edit, Disconnect, Remove]);
    // A computer that is up has nothing to log in to, whatever was said of an earlier failure; one being picked up again is not waiting for anybody.
    for status in [Status::Ready, Status::Connecting, Status::Reconnecting(1)] {
        for quiet in [false, true] {
            assert!(!computer_rows(status, quiet, true).contains(&SetUp), "{status:?}, quiet {quiet}");
        }
    }
}

#[test]
fn what_ssh_asks_a_person_is_a_login_and_a_host_key_that_was_never_trusted() {
    // A link that waits for a person says why in the words of its chip.
    assert!(asks_by_hand(Status::Stuck("needs a login"), false));
    assert!(asks_by_hand(Status::Stuck("unknown host key"), false));
    // A key that changed is looked into first, Cursio missing or another build there are mended on the computer: a yes typed in a terminal mends none of them.
    for short in ["host key changed", "no Cursio there", "other build there", "something else"] {
        assert!(!asks_by_hand(Status::Stuck(short), true), "{short}");
    }
    // A computer that could not be reached the first time says nothing of why: the shell's word is taken.
    assert!(asks_by_hand(Status::Failed, true));
    assert!(!asks_by_hand(Status::Failed, false));
    for status in [Status::Ready, Status::Connecting, Status::Reconnecting(3)] {
        assert!(!asks_by_hand(status, true), "{status:?}");
    }
}

#[test]
fn the_answer_row_is_there_while_ssh_waits_and_stands_after_the_try_again_and_before_the_rest() {
    use super::computer_menu::with_answer;
    // Nothing waits: the rows are what they were.
    for rows in [computer_rows(Status::Ready, false, false), computer_rows(Status::Failed, false, true)] {
        assert_eq!(with_answer(rows.clone(), false), rows);
    }
    // A computer that is being reached has no try again, and ssh asking is what it waits for: the answer is the first row.
    assert_eq!(with_answer(computer_rows(Status::Connecting, false, false), true), [Answer, Edit, Disconnect, Remove]);
    // After the try again, where there is one, and before the line that logs in by hand.
    assert_eq!(with_answer(computer_rows(Status::Reconnecting(2), false, false), true), [Again, Answer, Edit, Disconnect, Remove]);
    assert_eq!(with_answer(computer_rows(Status::Failed, false, true), true), [Again, Answer, SetUp, Edit, Disconnect, Remove]);
}

#[test]
fn the_words_of_the_try_again_of_a_link_that_does_not_answer_are_the_chips() {
    assert_eq!(Again.words(Status::Ready), crate::machines::RETRY_NOW);
}
