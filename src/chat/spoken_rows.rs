//! Which messages of the person's in a Thread were said into a call, and whether the turn that goes on began from one.
//!
//! A message that a call hands to a Thread is a row of the person's like any other: nothing in the row says how it was made. The window knows it from the book of what it said (`terminal::sends`)
//! only until the rows show the message, and the book lets it go then. So the Thread keeps the NAME of the row (`Rows::id_of`), which stays with the row while rows come in and go out around it,
//! is never another row's, and is lost where the rows are made again (a cut of the rows, a message taken back). It is never made of the words: two messages of the same words are two, and a row that says
//! what a spoken one said may be one that was typed. Nothing here depends on the call: a call that ended before the agent's tool came leaves it as it was.
//!
//! A session that is told again from its beginning (`Event::Reset`) makes every row again, so the places of the spoken ones are taken through the telling and named again when it has told its
//! rows (`Event::Resumed`): the agent tells the same messages in the same order, and a turn that was at work through the telling is the spoken one's still.
//!
//! The one question that the window asks of it is `spoken_turn`, asked when an agent's tool wants something begun for the person (`Workspace::hand_asked`): work that was asked for in speech is begun
//! by a press on it and by nothing else, and the call that is on is only one witness of it.

use super::filed_rows::RowId;
use super::{ChatLog, Item};

/// How many spoken rows a Thread remembers: the newest. A turn that began from an older one is long over.
pub(super) const MOST_KEPT: usize = 64;

/// What a telling again of the session takes through it: the agent and the session that the messages were said to, and the places of the ones that were said into a call.
pub(crate) type Through = (String, Option<String>, Vec<usize>);

impl ChatLog {
    /// Notes that the messages that stand at `places` were said into a call. A place is a number among the messages of the person's that the agent has been told, from 1, counted as
    /// `send_policy::Shown::users` counts them: the row that the window put for what was said before the agent was up is not one of them. A place that no row stands at is let be.
    pub fn keep_spoken(&mut self, places: &[usize]) {
        let early = self.early_row();
        let rows: Vec<usize> = self.items.iter().enumerate().filter(|(at, item)| matches!(item, Item::User { .. }) && Some(*at) != early).map(|(at, _)| at).collect();
        for place in places {
            if let Some(at) = place.checked_sub(1).and_then(|nth| rows.get(nth)) {
                self.mark_spoken_row(*at);
            }
        }
    }

    /// Whether the row at `at` is of a message that was said into a call.
    pub(super) fn is_spoken_row(&self, at: usize) -> bool {
        !self.spoken.is_empty() && self.items.id_of(at).is_some_and(|name| self.spoken.contains(&name))
    }

    /// The first row at or after `from` that is of a message said into a call, or none where no such row stands there. It is where the words of a call that is on begin: what was written in the Thread
    /// and what the agent did before the person spoke stand among the rows and are no words of the call, so a call that has said nothing has none, and a message that an earlier call said stands
    /// before `from`. The names are the ones that `keep_spoken` made, so a message that the line never took, or that was taken back, is not one.
    pub(crate) fn first_spoken_row_from(&self, from: usize) -> Option<usize> {
        if self.spoken.is_empty() {
            return None;
        }
        (from..self.items.len()).find(|&at| matches!(self.items.get(at), Some(Item::User { .. })) && self.is_spoken_row(at))
    }

    /// Notes that the row at `at` is of a message that was said into a call. The names of rows that are gone are let go of, and then the oldest of the rest where there are more than are of use.
    pub(super) fn mark_spoken_row(&mut self, at: usize) {
        let Some(name) = self.items.id_of(at) else { return };
        if self.spoken.contains(&name) {
            return;
        }
        self.spoken.push(name);
        let rows = &self.items;
        self.spoken.retain(|kept: &RowId| rows.place_of(*kept).is_some());
        let over = self.spoken.len().saturating_sub(MOST_KEPT);
        self.spoken.drain(..over);
    }

    /// Whether the turn that goes on began from words that were said into a call, or took such words in: the last turn that began from a message of the person's, whether it is at work or over (a tool of
    /// the agent that comes a little late, or a turn that the agent goes on with by itself, is of the turn that was asked for). Another message of the person's that begins a turn makes it the other
    /// one's, and a message that only waits behind a turn is no turn yet. What a session tells of its history is no message that was said here, unless the Thread kept it so (`keep_spoken`).
    pub fn spoken_turn(&self) -> bool {
        if self.spoken.is_empty() {
            return false;
        }
        let rows = self.items.as_slice();
        let Some(last) = rows.iter().rposition(|item| matches!(item, Item::User { queued: false, .. })) else { return false };
        let Some(run) = self.run_of(last) else { return false };
        let end = run.end.unwrap_or(rows.len() - 1);
        (run.start..=end).any(|at| matches!(rows.get(at), Some(Item::User { queued: false, .. })) && self.is_spoken_row(at))
    }

    /// The places of the messages of the person's that were said into a call, counted as `keep_spoken` counts them.
    fn spoken_places(&self) -> Vec<usize> {
        let early = self.early_row();
        let (mut place, mut found) = (0, Vec::new());
        for (at, item) in self.items.iter().enumerate() {
            if matches!(item, Item::User { .. }) && Some(at) != early {
                place += 1;
                if self.is_spoken_row(at) {
                    found.push(place);
                }
            }
        }
        found
    }

    /// What the Thread takes through a telling again of its session (`Event::Reset`, which makes every row again): the places of what was said into a call, and the session that they were said in.
    /// A telling that comes where there is nothing to take leaves what an earlier one took as it was.
    pub(super) fn spoken_through_reset(&mut self) -> Option<Through> {
        let places = self.spoken_places();
        if places.is_empty() { self.spoken_again.take() } else { Some((self.who.clone(), self.session.clone(), places)) }
    }

    /// The agent and the session that the Thread is told again from have a name (`self.who` is the agent's already): what was taken through the telling is for the agent and the session that it was
    /// taken from, and for no other. A name that is missing on one side or the other is not told apart from the one that is there.
    pub(super) fn spoken_session_named(&mut self, session: Option<&str>) {
        let here = self.who.trim();
        let other = self.spoken_again.as_ref().is_some_and(|(agent, was, _)| {
            let another_agent = !agent.trim().is_empty() && !here.is_empty() && agent.trim() != here;
            another_agent || matches!((was.as_deref(), session), (Some(then), Some(now)) if then != now)
        });
        if other {
            self.spoken_again = None;
        }
    }

    /// The session has told its rows again to their end (`told`: whether it has any to tell): what was taken through the telling is named again by its places among them, or let go of where the
    /// agent told no rows, for there is nothing to name.
    pub(super) fn spoken_told_again(&mut self, told: bool) {
        let Some((_, _, places)) = self.spoken_again.take() else { return };
        if told {
            self.keep_spoken(&places);
        }
    }
}
