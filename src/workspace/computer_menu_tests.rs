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
    // A key that changed is looked into first, Cursio missing or another build there are mended on the computer: a yes typed in a terminal mends none of them. A question that
    // was not answered is mended by asking it again, in the window, and not by a line typed by hand.
    for short in ["host key changed", "no Cursio there", "other build there", "needs an answer", "something else"] {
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

#[test]
fn a_popover_with_no_room_under_its_heading_opens_over_it_where_there_is_more_room() {
    use super::computer_menu::rises;
    // Room enough under the heading: under it, whatever lies over it.
    assert!(!rises(200.0, 1000.0, 300.0));
    assert!(!rises(600.0, 1000.0, 300.0));
    // A heading low in a window that is too short for the popover under it, with room over it: over it.
    assert!(rises(500.0, 700.0, 300.0));
    // A heading so near the top that there is more room under it than over it: under it, though the window is too short for the popover.
    assert!(!rises(40.0, 180.0, 400.0));
    // A window shorter than the popover on both sides: where there is more room, which is over a heading in its lower half and under one in its upper half.
    assert!(rises(150.0, 180.0, 400.0));
    assert!(!rises(60.0, 180.0, 400.0));
}

#[test]
fn the_guess_of_the_popovers_height_grows_with_the_reason_and_the_rows_and_stops_at_the_lines_the_menu_shows() {
    use super::computer_menu::popover_height;
    let short = popover_height("a short line", 3);
    assert!(popover_height(&"a word ".repeat(60), 3) > short, "a longer reason is taller");
    assert!(popover_height("a short line", 4) > short, "a row more is taller");
    assert!(popover_height("", 3) <= short, "no reason is not taller than a short one");
    // The menu cuts the reason at its last line, so a reason of a thousand words is as tall as one of three hundred.
    assert_eq!(popover_height(&"a word ".repeat(1000), 3), popover_height(&"a word ".repeat(300), 3));
}
