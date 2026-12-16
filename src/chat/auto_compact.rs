//! Where an agent says that it compacts the context by itself, and the room that is left before that.
//!
//! Some agents sum their context up on their own account when it fills, and a few say where: Claude Code lists the buffer that it keeps free for it in its answer to `/context`, beside the free
//! space, and its SDK has the point itself. Said, the point is in the tray of the ring and nowhere else (`chat_ui::cursor::tray`). Not said, it is not made up: no share of the window is
//! the same for every agent, and the window of a model, what an account may use, what a cache holds and the point of compaction are four things and never one number read as another.
//!
//! What an agent says is a `Limit`, which the `Readout` keeps with the settings it was said under, the model and the window it works with. It goes when the session does (another session, a
//! clear, a reset), when another agent comes up, when the model or the window changes, and when the agent says there is none (`Event::AutoCompact { limit: None }`: it is off, or the
//! answer that said it could not be read); and it is read against the usage that the Thread has now (`ChatLog::compacts_at`), so that a number said for another window is no point of this one.

use super::{ChatLog, Usage};
use serde::{Deserialize, Serialize};

/// How an agent said where it compacts the context by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Limit {
    /// At this many tokens, which the agent said for a window of `window` tokens: the number is that window's, and no point of any other.
    Tokens { at: u64, window: u64 },
    /// At this share of the window, in parts per thousand (`850` is 85%), whatever the window is.
    Share { per_mille: u16 },
}

impl Limit {
    /// The point in tokens against a window of `size` tokens. None where the window is not said (a share has nothing to be a share of), where a count of tokens was said for another window, and
    /// where the point is not inside the window: nothing, all of it, or more.
    pub fn tokens(self, size: u64) -> Option<u64> {
        if size == 0 {
            return None;
        }
        let at = match self {
            Limit::Tokens { at, window } if window == size => at,
            Limit::Tokens { .. } => return None,
            Limit::Share { per_mille } => u64::try_from(u128::from(size) * u128::from(per_mille) / 1000).ok()?,
        };
        (at > 0 && at < size).then_some(at)
    }
}

/// How much is left of the context before the point, for the count that the agent said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Room {
    /// The agent has not said how much its context holds (a count of nothing is no count, `Usage::counted`): there is no room to say, and the point is not taken for it.
    Unknown,
    /// This many tokens before the point.
    Left(u64),
    /// The count has reached the point or passed it. Nothing is said of what the agent does about it: it may compact at once, at the next turn, or not at all.
    Past,
}

/// The room that `usage` leaves before the point `at`.
pub fn room(usage: &Usage, at: u64) -> Room {
    if !usage.counted() {
        return Room::Unknown;
    }
    match at.checked_sub(usage.used) {
        Some(left) if left > 0 => Room::Left(left),
        _ => Room::Past,
    }
}

impl ChatLog {
    /// Where the agent compacts the context by itself, in tokens, as it said it for the model and the window that the Thread has now: none where it said nothing, where it said it for another
    /// window, and where there is no window said to put a share of it against.
    pub fn compacts_at(&self) -> Option<u64> {
        self.readout.limit()?.tokens(self.usage.as_ref()?.size)
    }
}
