//! What the row of an update says once a press of `Reconnect now` has an end (`after_reconnect`): the end that the window tells, and the time that ran out, each leave the row in a state that is
//! no longer waiting, and only for the press that stands. The end of an earlier press, and an end where no press is on its way, change nothing. No sentence is pinned: what is read is which
//! state the row comes to, and for a failure that ssh's own reason is in it once.

use crate::settings_ui::computers::{Reconnect, Updating, after_reconnect};

const WHY: &str = "ssh: connect to host away port 22: Connection refused";

fn every_end() -> Vec<(&'static str, Reconnect)> {
    vec![
        ("connected", Reconnect::Connected),
        ("not open", Reconnect::NotOpen),
        ("closed", Reconnect::Closed),
        ("failed", Reconnect::Failed(WHY.to_string())),
        ("took long", Reconnect::TookLong),
    ]
}

#[test]
fn an_end_of_the_press_that_stands_leaves_the_row_in_a_state_that_is_not_waiting() {
    let waiting = Updating::Reconnecting(3);
    for (what, end) in every_end() {
        // The window says it of the computer, with no number of its own, and the time that was given to the press says it with the press's number.
        for attempt in [None, Some(3)] {
            let after = after_reconnect(Some(&waiting), attempt, "away", end.clone()).unwrap_or_else(|| panic!("{what}, {attempt:?}: the row is told how it ended"));
            assert!(!after.is_busy(), "{what}, {attempt:?}: the row is not left waiting");
            match (&end, &after) {
                (Reconnect::Failed(_), Updating::Failed(words)) => assert_eq!(words.matches(WHY).count(), 1, "the reason is said once: {words}"),
                (Reconnect::Failed(_), other) => panic!("a connection that failed is a failure: {other:?}"),
                (_, Updating::Done { reconnect, .. }) => assert!(!reconnect, "{what}: nothing is offered again"),
                (_, other) => panic!("{what}: an end that is no failure is done: {other:?}"),
            }
        }
    }
}

#[test]
fn the_time_that_ran_out_for_an_earlier_press_ends_nothing_of_a_later_one() {
    let waiting = Updating::Reconnecting(3);
    for (what, end) in every_end() {
        for earlier in [1, 2, 4] {
            assert_eq!(after_reconnect(Some(&waiting), Some(earlier), "away", end.clone()), None, "{what}: the end of press {earlier} is not the end of press 3");
        }
    }
}

#[test]
fn an_end_where_no_press_is_on_its_way_changes_nothing() {
    let rows = [
        None,
        Some(Updating::Busy("Updating".to_string())),
        Some(Updating::Done { words: "Done".to_string(), reconnect: true }),
        Some(Updating::Done { words: "Done".to_string(), reconnect: false }),
        Some(Updating::Failed("failed".to_string())),
    ];
    for (what, end) in every_end() {
        for row in &rows {
            for attempt in [None, Some(3)] {
                assert_eq!(after_reconnect(row.as_ref(), attempt, "away", end.clone()), None, "{what}, {row:?}, {attempt:?}: nothing was pressed, so nothing ended");
            }
        }
    }
}
