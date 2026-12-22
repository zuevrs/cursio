//! Where the row of a message that a reply put in a Thread stands, read by the name of that row (`Rows::id_of`) and never by a count of rows.
//!
//! A reply is handed to the Thread by a road of its own, and the Thread shows it as a row of the person's like any other: nothing in the row says whose it is. The book of the Thread
//! (`terminal::sends`) knows where the row will stand among the messages of the person's until the Thread shows it, and lets the message go then. What a count of rows cannot say afterwards is
//! which row is the reply's once the queue is no longer taken up in the order it was told: the person may take a message out of it, move one or send one now, and the program may end or
//! begin again. So the first time the Thread is asked, the row is found by its place, as the book counts places (and as `keep_spoken` finds the row of a spoken message), and named; from then
//! on the name is what is asked. A name stays with its row while rows come in and go out around it, while one that waits is moved, and while a steer that the agent gives back puts the row from the
//! turn to the front of the queue again (`ChatLog::steer_given_back`: the sheet then reads that the message waits, not that the turn has it). It is never another row's, and it finds nothing where
//! the row was taken out, cut, combined with another or told again from the start: the answer is then `Seat::Gone`, which the sheet never reads as received.
//!
//! Nothing here reads what a row says: two messages of the same words are two, and a row that says what a reply said may be one that was typed.

use crate::chat::filed_rows::RowId;
use crate::chat::{ChatLog, Item};
use crate::reply_group::Seat;

#[cfg(test)]
mod tests;

/// The row that stands at `place` among the messages of the person's that the agent has been told, counted from 1 as `send_policy::Shown::users` counts them: the row that the window put for
/// what was said before the agent was up is not one of them. None where no row stands there (the Thread shows fewer messages than that).
fn told_user_row(log: &ChatLog, place: usize) -> Option<usize> {
    let early = log.early_row();
    log.items.iter().enumerate().filter(|(at, item)| matches!(item, Item::User { .. }) && Some(*at) != early).map(|(at, _)| at).nth(place.checked_sub(1)?)
}

/// Where the Thread stands the row of one message that a reply handed to it: waiting behind the turn at work, or having had its turn (or taken into it), or no row that is the message's.
///
/// `pin` is the name that this Thread gave the row when it was asked before; with it the answer is the row's own, whatever happened to the rows around it since. Without it the row is the one at
/// `place` (what the book said, as `Sends::place_of` counts it), and it is named now: the second part of the answer is the name to keep, none only where no row stands at the place. None
/// altogether where there is nothing to go by (no name and no place).
pub(super) fn seat_in(log: &ChatLog, place: Option<usize>, pin: Option<RowId>) -> Option<(Seat, Option<RowId>)> {
    let name = match pin {
        Some(name) => name,
        None => {
            let Some(at) = told_user_row(log, place?) else { return Some((Seat::Gone, None)) };
            let Some(name) = log.items.id_of(at) else { return Some((Seat::Gone, None)) };
            name
        }
    };
    let seat = match log.items.place_of(name).and_then(|at| log.items.get(at)) {
        Some(Item::User { queued: true, .. }) => Seat::Waiting,
        Some(Item::User { queued: false, .. }) => Seat::Turn,
        _ => Seat::Gone,
    };
    Some((seat, Some(name)))
}
