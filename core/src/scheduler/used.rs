//! What the agent of a run used, as its own session file says it, and how the host comes to that file.
//!
//! The file is found by the session that the pane of the run's seat last said it was in. By the time a run is seen to be over its pane may be gone (the agent ended and closed it), so what each pane said is
//! noted at every look, for the panes that the host started and can show to be those panes (`Held`), and is read from the note when the run is over. Nothing here reads a file or knows a socket: the
//! host hands in what the files said. What is not told is none, which is not zero: a seat whose agent said no session, a session whose file is not here, and a run with a seat that cannot be told, are
//! no number at all, and nothing is made up for them.

use super::{Held, Seat};
use crate::runs::Spent;
use crate::sessions::Digest;
use crate::wire::PaneInfo;
use std::collections::HashMap;

/// How many panes are noted at once, at most. A note is let go of when the run that asks for it is over; this bounds what is never asked for (a program that happens to start an agent), so that the table cannot
/// grow for ever. The oldest goes first.
pub(super) const MOST_NOTES: usize = 256;

/// What a pane last said of its session.
#[derive(Debug)]
struct Heard {
    /// Counted by the table when the note is made, so that the oldest is found when there are too many.
    order: u64,
    /// The name that the run gave the pane: with the run's own number in it, so no other run's pane has it.
    name: String,
    session: String,
    /// The folder the pane was in, where the agent keeps the session's file by it.
    cwd: Option<String>,
}

/// The session that each pane of this computer last said it was in, by the number of the pane.
#[derive(Debug, Default)]
pub(super) struct Said {
    panes: HashMap<u32, Heard>,
    made: u64,
}

impl Said {
    /// Notes what the panes that `server` lists say of their sessions. Only a pane that `held` shows to be the seat of a run that this host started, on that server, is noted: the number of a pane is its own
    /// only on the server that gave it, and the session of a person's Terminal that has the number of an older seat is not that seat's.
    pub(super) fn note(&mut self, server: u64, panes: &[PaneInfo], held: &Held) {
        for pane in panes {
            let Some(name) = pane.name.as_deref() else { continue };
            let Some(session) = pane.status.as_ref().and_then(|status| status.session.as_deref()) else { continue };
            if !held.is_kept("", pane.id, name, Some(server)) {
                continue;
            }
            self.made += 1;
            self.panes.insert(pane.id, Heard { order: self.made, name: name.to_string(), session: session.to_string(), cwd: pane.cwd.clone() });
        }
        if self.panes.len() > MOST_NOTES
            && let Some(oldest) = self.panes.iter().min_by_key(|(_, heard)| heard.order).map(|(id, _)| *id)
        {
            self.panes.remove(&oldest);
        }
    }

    /// The session that the pane of `seat` last said it was in, and the folder it was in: what is noted for that seat by its name, and for no other pane that has the number now.
    pub(super) fn of(&self, seat: &Seat) -> Option<(&str, Option<&str>)> {
        // Pane numbers and run names can coincide on different computers. Only local panes were noted.
        if seat.machine.as_deref().is_some_and(|machine| !machine.is_empty()) {
            return None;
        }
        let heard = self.panes.get(&seat.pane)?;
        (heard.name == seat.name).then_some((heard.session.as_str(), heard.cwd.as_deref()))
    }

    /// Lets go of the note of a seat whose run is over and has been told of.
    pub(super) fn release(&mut self, seat: &Seat) {
        if self.of(seat).is_some() {
            self.panes.remove(&seat.pane);
        }
    }

    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.panes.len()
    }
}

/// What the seats of one run used, as the files of their sessions say it: one entry for each seat, none where the seat's session could not be read. Each part is told only where every seat tells it: a sum
/// that leaves out a seat is less than the run used, and what is not whole is not told. The cost is what the agent itself recorded in its file; a digest says none of it as a zero, where a recorded zero
/// and no record are not told apart, so a zero is no cost here and is left out, as `cost is not recorded`.
pub(super) fn of_seats(seats: &[Option<Digest>]) -> Option<Spent> {
    if seats.is_empty() {
        return None;
    }
    let tokens = whole(seats.iter().map(|seat| seat.as_ref().and_then(|digest| digest.usage).map(|usage| usage.total())));
    let cost_nanos = whole(seats.iter().map(|seat| seat.as_ref().map(|digest| digest.cost_nanos).filter(|nanos| *nanos > 0)));
    (tokens.is_some() || cost_nanos.is_some()).then_some(Spent { tokens, cost_nanos })
}

/// The sum of the parts where every one is there, and none where one is not.
fn whole(mut parts: impl Iterator<Item = Option<u64>>) -> Option<u64> {
    parts.try_fold(0u64, |sum, part| part.map(|part| sum.saturating_add(part)))
}
