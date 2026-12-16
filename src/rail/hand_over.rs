//! The card of the rail when it goes from one agent's tile to the next's: what the pointer has to mean for it to go (`Intent`), and how what is in the
//! card gives way to what comes (`phase`). The rule is data, with no window and no clock of its own: the host tells it the time and the tile the pointer
//! is on, the card's view tells it how long a hand-over has gone, and each draws what it answers. Where motion is not wanted (Reduce motion, a scripted
//! run) none of it is asked, and the card goes in one frame as it always did.
//!
//! `transfer` is the other hand-over of a card: the words a person has typed in it, on their way to the composer of the Thread (`rail::draft` keeps them).

use std::time::Duration;

// Built for the tests alone until a card calls it, as `rail::draft` is: both lose the `cfg(test)` together.
#[cfg(test)]
pub mod transfer;

/// How long the pointer has to stay on a tile before the card that is open goes to it, in milliseconds. A hand that goes along the column crosses a tile (about 30
/// points) in less than this at a walk, so the cards of the tiles it passes over are not drawn one after another, each gone before it was read.
pub const INTENT: u64 = 60;

/// The tile the pointer is on, and since when, kept from one look to the next. Times are milliseconds on any clock that does not go back.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Intent {
    on: Option<(usize, u64)>,
}

impl Intent {
    /// The pointer is on `slot` (none: on no tile) at `now`, and the card that is open is on `open` (none: no card). Gives the tile that the card is to go to now,
    /// once, when the pointer has been on it for `INTENT`. A pointer that is on no tile, or on the tile the card is on already, waits for nothing: a hand that went
    /// along the column and came back to where it began changes nothing, and neither does one that is on the card.
    pub fn over(&mut self, slot: Option<usize>, open: Option<usize>, now: u64) -> Option<usize> {
        let Some(slot) = slot.filter(|slot| Some(*slot) != open) else {
            self.on = None;
            return None;
        };
        let since = match self.on {
            Some((was, since)) if was == slot => since,
            _ => {
                self.on = Some((slot, now));
                now
            }
        };
        if now.saturating_sub(since) >= INTENT {
            self.on = None;
            Some(slot)
        } else {
            None
        }
    }

    /// How many milliseconds from `now` until the tile that is waited on has had the pointer for `INTENT` (none: no tile is waited on). It is the time to look
    /// for the pointer again, if nothing is said before.
    pub fn wait(&self, now: u64) -> Option<u64> {
        self.on.map(|(_, since)| (since + INTENT).saturating_sub(now))
    }

    /// Gives up what was waited on: the card goes where it is told to, or the tiles are gone.
    pub fn forget(&mut self) {
        self.on = None;
    }
}

/// How long the card that stood takes to go, and then how long the one that comes takes to come: the two halves of `Motion::FAST`, one after the other, so
/// that at no moment are both drawn (nothing is drawn twice, and nothing flashes).
pub const OUT: Duration = Duration::from_millis(50);
pub const IN: Duration = Duration::from_millis(50);

/// What the content of the card is `since` a hand-over began.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// The card that stood is still drawn, at this opacity: slow at first and then quickly, as what goes away does.
    Out(f32),
    /// The card that comes is drawn at this opacity: quickly at first and then settling, as what comes does.
    In(f32),
    /// The hand-over is over: the card is drawn whole.
    Done,
}

/// The phase of a hand-over `since` it began. `level` is how much of the card that stood was showing then: 1 for a card at rest, less for one that was still coming
/// in when another hand-over began, so that it goes on from where it was and does not jump up to be seen going.
pub fn phase(since: Duration, level: f32) -> Phase {
    if since < OUT {
        let t = since.as_secs_f32() / OUT.as_secs_f32();
        Phase::Out(level * (1.0 - t * t))
    } else if since < OUT + IN {
        let t = (since - OUT).as_secs_f32() / IN.as_secs_f32();
        Phase::In(1.0 - (1.0 - t) * (1.0 - t))
    } else {
        Phase::Done
    }
}
