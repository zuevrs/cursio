//! The glide of a mouse wheel over the list of a Thread (`MessageScroller`): a turn of a notched wheel moves the rows over about a tenth of a
//! second and a half, and not in the one frame that hears it. A trackpad is not touched: its finger and the momentum that the system gives
//! it after the finger lifts are already smooth, and what they do is the list's own, as it was.
//!
//! One move, never a queue. The first notch begins a move of its distance from rest. A notch that comes while the move runs the same way is
//! added to where the move goes, and the move goes on from where it is at the speed it has (`Glide::retarget`), so a hand that spins the
//! wheel gets one move that keeps up with it and is over a tenth of a second and a half after the last notch, and not a string of moves
//! that each take their time one after the other. A notch the other way lets go of what was left and turns from where the rows are, at rest:
//! carrying the speed over would first take the rows on, past where the reader is looking, for a part of a second.
//!
//! What the move gives the list is a distance from where it stands (`ListState::scroll_by`) and never a place counted from the top: the rows
//! above the screen may be measured again or may grow while the move runs, a place counted from the top would then be another one, and the list
//! keeps its place by a row and how far into it. The same reason keeps the 40 points of padding of the Thread out of it (`Padded`): a distance
//! has no end to be wrong about, and the move is held within the room that the list has when the notch is turned.
//!
//! The move is a pure function of time (`Glide`): a frame that comes late gives the list what is due at that moment and no more, and a test
//! says where the rows are at any millisecond. Where motion is not wanted (`widgets::moves`: Reduce motion, a scripted run) there is no move at
//! all, the notch is left to the handler of the wheel under the glide and the rows jump, as they did.

use super::RETAKE;
use crate::design::springs::{Glide, SOFT, Spring};
use std::time::Instant;

/// How much quicker than the table's soft move the glide of the wheel runs. A notch is over in about 150 ms, ten of them spun in under 350, and the
/// first frame after one already shows a fifth of it: the rows answer the hand at once and settle without a swing (`SOFT` is damped to the edge of
/// critical, so there is none).
const QUICKER: f32 = 1.6;

/// The spring of the glide (the table's `SOFT`, made `QUICKER`).
pub(in crate::chat_ui) fn spring() -> Spring {
    SOFT.quicker(QUICKER)
}

/// What is not worth a move: a notch that has no more room than this to go is left to the handler of the wheel under the glide, which has nowhere to take it either.
const NOTHING: f32 = 0.01;

/// How far the list can still go from where it stands, each way, in points: the rows that are above the first one in view and the way to the
/// end of the list, with its padding.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::chat_ui) struct Room {
    /// Towards the start of the Thread.
    pub up: f32,
    /// Towards its end.
    pub down: f32,
}

/// What the move gives the list in one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::chat_ui) struct Step {
    /// The distance to take the list on: later in the Thread when it is more than nothing.
    pub by: f32,
    /// Whether the move goes on, so that another frame is wanted.
    pub more: bool,
}

/// The move of one list, in points from where it began; none while no notch is being given.
#[derive(Debug, Default)]
pub(in crate::chat_ui) struct Wheel {
    glide: Option<Glide<1>>,
    /// How much of the move the list has been given: the move's own number at the last frame.
    given: f32,
}

impl Wheel {
    /// A turn of the wheel of `by` points (later in the Thread when it is more than nothing) at `now`, over a list that has `room` as it stands. True when
    /// the move has the notch: the event is the move's and nothing else is to move the rows for it. False when the notch is left to whatever is
    /// next in line, which is only a list that has no more room that way (and a move that was on its way the other way is let go of).
    pub(in crate::chat_ui) fn tick(&mut self, by: f32, room: Room, now: Instant) -> bool {
        if !by.is_finite() || by == 0.0 {
            return false;
        }
        // Where the move is going, and where a notch begins from: the end of the move where it runs the same way. A move that goes the other way is let
        // go of, and the notch begins from where the rows are now, at rest.
        let (base, onward) = match self.glide {
            Some(glide) if (glide.target()[0] - self.given) * by >= 0.0 => (glide.target()[0], true),
            Some(glide) => (glide.at(now)[0], false),
            None => (0.0, false),
        };
        // The list is taken as far as it can go from where the move would leave it, and no further: `rest` is what is already to come.
        let rest = base - self.given;
        let take = if by > 0.0 { by.min(room.down - rest).max(0.0) } else { by.max(-room.up - rest).min(0.0) };
        // A hand that goes towards the end and lands within a few points of it is at the end: the list takes it and follows it again, as `Padded` does for
        // a hand that sets the offset.
        let take = if take > 0.0 && room.down - rest - take <= RETAKE { room.down - rest } else { take };
        if take.abs() < NOTHING {
            if onward {
                // Nowhere further to go that way, and the move is on its way there: it takes the notch in, for the handler under it would move the rows
                // by it at once on top of the move.
                return true;
            }
            // Nowhere to go that way. What was left of a move the other way is let go of, as a notch the other way does, and the rows stay where they are;
            // the notch is left to the handler under the glide (the false that is returned says so).
            self.cancel();
            return false;
        }
        let to = base + take;
        if onward && let Some(glide) = self.glide.as_mut() {
            glide.retarget([to], now);
        } else {
            self.glide = Some(Glide::between(spring(), [base], [to], now));
        }
        true
    }

    /// What the move gives the list in the frame that is drawn at `now`: where it is, less what the list has had. Where motion is not wanted, or once the move
    /// is over, it is all that is left of it, and the move ends.
    pub(in crate::chat_ui) fn step(&mut self, now: Instant) -> Step {
        let Some(glide) = self.glide else {
            return Step { by: 0.0, more: false };
        };
        let at = glide.drawn(now)[0];
        let by = at - self.given;
        let over = !crate::widgets::moves() || glide.settled(now);
        if over {
            self.cancel();
        } else {
            self.given = at;
        }
        Step { by, more: !over }
    }

    /// What was left of the move is let go of, and the rows stay where they are: a hand took the list some other way (a finger of a pad, a jump).
    pub(in crate::chat_ui) fn cancel(&mut self) {
        self.glide = None;
        self.given = 0.0;
    }

    /// Whether a move is on its way (for the tests: the list's own frames ask `step`).
    #[cfg(test)]
    pub(in crate::chat_ui) fn is_going(&self) -> bool {
        self.glide.is_some()
    }
}
