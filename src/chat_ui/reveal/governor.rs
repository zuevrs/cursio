//! How fast the answer that is being written comes into view, as data: `Governor` is told when text arrived and says how much of it is shown
//! at a moment. It reads no clock and draws nothing, so the profiles of a real stream are tables in its tests.
//!
//! Why it is there. An agent's words come in pieces: the study of 400 logs of agent runs (`design20_thread_reveal`, `measure/arrivals.tsv`) found
//! a median piece of 18 characters, one in ten of 93 or more and one in a hundred of 300 or more, with a gap before the next that is 48 ms at
//! the median but 409 ms or more one time in ten. Shown as they come, a long pause is followed by a burst that is on the screen in one frame,
//! and the list jumps by what it holds. The governor leaves the pauses alone (nothing is made up, a pause is a pause) and spreads each BURST
//! over the time it takes to read it:
//!
//! - a piece takes `chars / SPEED` seconds to come in, never less than one step and never more than `SPREAD_MAX_MS`, so a small piece (the
//!   steady stream of a fast agent is all small pieces) is as quick as it was, and a wall of 4,000 characters is a quick wipe, not a frame;
//! - the pieces that are coming in at once add up, so a stream that is as fast as it can be is not held back: what is shown is never more
//!   than a third of a second behind what came;
//! - what is shown changes at most once in `STEP_MS` (29 steps in a second) and only by whole words, so that a half word never flashes (the
//!   rest of a word that the stream stopped in is waited for for as long as `HOLD_MS`, and not at all when the turn is over);
//! - when the turn ends, or something else follows the answer, what is left comes in within `END_MS` and one step; where the page has put the list on
//!   the message that was sent (`end_at_once`) it comes in at the next look, whatever the clock says.

use super::cut;

/// What is shown changes at most this often (milliseconds): 34 is 29 steps in a second, and the frames in between show the same words.
pub const STEP_MS: u64 = 34;
/// How many characters a second a piece of words is let into view at, when it is a piece of some size: the speed of a fast reader's eye,
/// well above what an agent writes for long, so what is shown is not slower than the stream.
pub const SPEED: u64 = 700;
/// The least time a piece takes to come in: one step. A piece of 23 characters or fewer is shown at its first step.
pub const SPREAD_MIN_MS: u64 = STEP_MS;
/// The most time a piece takes to come in: what is shown is never further behind what came than this (and a step).
pub const SPREAD_MAX_MS: u64 = 300;
/// How long the rest of a word that the stream stopped in is waited for before it is shown as it is. The rest is nearly always the next piece, and a stop of a few hundred
/// milliseconds is a pause of the stream (one in ten gaps is 409 ms or more): the word that was cut in two stood in view as half of itself for the whole pause, and then
/// grew (the measure of a stand-in's run, and `De` and then `ploy` in a frame of the owner's). A stream that really stopped is left with its last word whole, and after
/// this it is shown as it is, so that a word that has no end is never held for ever.
pub const HOLD_MS: u64 = 1500;
/// How long the end of a turn is given to show what is left: the last step is at most this and a step after the end.
pub const END_MS: u64 = 100;
/// How much of the first piece of an answer is in view as it comes: about the first words. A row with nothing in it is never drawn, and
/// what brings the row in is its own rise; what is more in that piece comes into view as a piece does.
pub const FIRST_CHARS: usize = 24;

/// A piece of words that came, and over what time it comes into view.
#[derive(Clone, Copy, Debug)]
struct Ramp {
    at: u64,
    chars: usize,
    spread: u64,
}

impl Ramp {
    /// How much of it is in view at `t`, from 0 to 1.
    fn progress(&self, t: u64) -> f64 {
        if t <= self.at { 0.0 } else { ((t - self.at) as f64 / self.spread as f64).min(1.0) }
    }
}

/// The end of the turn: when it was seen and what was in view then, and whether what is left is due at the next look and not over `END_MS`.
#[derive(Clone, Copy, Debug)]
struct Ending {
    at: u64,
    shown: usize,
    at_once: bool,
}

/// What to draw at a moment, and when to ask again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    /// How many characters of the text are shown.
    pub chars: usize,
    /// The same, as the byte place where the text is cut.
    pub bytes: usize,
    /// The time, in milliseconds, of the next frame that shows something else; none when nothing will, until something arrives or the
    /// turn ends.
    pub next: Option<u64>,
}

/// The pace of one answer that is being written.
#[derive(Clone, Debug)]
pub struct Governor {
    /// Characters that came, in all.
    arrived: usize,
    /// Characters of the pieces that have come into view whole.
    settled: usize,
    /// The pieces that are coming into view.
    ramps: Vec<Ramp>,
    /// When the last piece came.
    last_at: u64,
    /// What was shown by the last frame: it never goes back.
    shown: usize,
    /// Where `shown` ends in the text, in both counts: the next cut is looked for from there, so that a frame walks the words that came
    /// since and not the whole answer. A hint only: it is left when it does not fit the text (`cut::place_of`).
    at: cut::Place,
    ending: Option<Ending>,
}

impl Governor {
    /// An answer of which `shown` characters are in view already (and all that came, so nothing waits), at `now`.
    pub fn begin(now: u64, shown: usize) -> Governor {
        Governor { arrived: shown, settled: shown, ramps: Vec::new(), last_at: now, shown, at: cut::Place::START, ending: None }
    }

    /// The text now has `total` characters, at `now`: what is more than there was is a piece, and comes into view over its time.
    pub fn arrive(&mut self, now: u64, total: usize) {
        if total <= self.arrived {
            return;
        }
        if self.arrived == 0 && self.shown == 0 {
            let first = total.min(FIRST_CHARS);
            (self.settled, self.arrived, self.last_at) = (first, first, now);
            if total <= first {
                return;
            }
        }
        let chars = total - self.arrived;
        let spread = (chars as u64 * 1000 / SPEED).clamp(SPREAD_MIN_MS, SPREAD_MAX_MS);
        self.ramps.push(Ramp { at: now, chars, spread });
        self.arrived = total;
        self.last_at = now;
    }

    /// The turn is over, or something else follows the answer: what is left comes into view within `END_MS` and a step of now.
    pub fn end(&mut self, now: u64) {
        self.ending.get_or_insert(Ending { at: now, shown: self.shown, at_once: false });
    }

    /// The page put the list on the message that was sent, so the reader is away from the end of the answer: what is left comes into view at the next
    /// look, whatever the time is, and not within `END_MS` of a clock that may not go by (a run that is stepped by hand gives a frame no time at all, and
    /// the page works out the room under the answer from what is in view, so a pace that still waits for the clock leaves it the first words of a long
    /// answer). It is the same as `end` for what is shown, never more than came and never a cut of it: only the wait is gone.
    pub fn end_at_once(&mut self) {
        self.ending.get_or_insert(Ending { at: 0, shown: self.shown, at_once: true }).at_once = true;
    }

    /// How many characters came, in all.
    pub fn arrived(&self) -> usize {
        self.arrived
    }

    /// Whether `end` or `end_at_once` was called.
    pub fn is_ending(&self) -> bool {
        self.ending.is_some()
    }

    /// What the text has of its characters that is not in view yet, as it was at the last frame.
    #[cfg(test)]
    pub fn waiting(&self) -> usize {
        self.arrived.saturating_sub(self.shown)
    }

    /// What is in view at `now`, of `text` (all that came). The moments are the steps of a grid of `STEP_MS`: two frames in one step show the
    /// same, so what is shown changes at most 29 times a second whatever the frame rate is.
    pub fn show(&mut self, now: u64, text: &str) -> Frame {
        let t = now - now % STEP_MS;
        let mut settled = self.settled;
        self.ramps.retain(|ramp| {
            let over = ramp.at + ramp.spread <= t;
            if over {
                settled += ramp.chars;
            }
            !over
        });
        self.settled = settled;
        let mut raw = self.settled as f64 + self.ramps.iter().map(|ramp| ramp.chars as f64 * ramp.progress(t)).sum::<f64>();
        if let Some(end) = self.ending {
            let way = if end.at_once { 1.0 } else { (t.saturating_sub(end.at) as f64 / END_MS as f64).min(1.0) };
            raw = raw.max(end.shown as f64 + self.arrived.saturating_sub(end.shown) as f64 * way);
        }
        let mut next = None;
        let place = if raw + 1e-6 >= self.arrived as f64 {
            // All that came is due. The end of the text may be the middle of a word when the stream stopped in one (`may_go_on`): it waits for its rest a
            // moment, unless the turn is over. A word that a mark ends is whole.
            let all = cut::place_of(text, self.at, self.arrived);
            let holds_until = self.last_at + HOLD_MS;
            if self.ending.is_none() && cut::may_go_on(text) && t < holds_until {
                next = Some(holds_until.div_ceil(STEP_MS) * STEP_MS);
                // Never nothing: the first word of an answer is shown as it is, though its end is not known.
                match cut::snap_place(text, all) {
                    held if held.chars == 0 && self.shown == 0 => all,
                    held => held,
                }
            } else {
                all
            }
        } else {
            next = Some(t + STEP_MS);
            cut::snap_place(text, cut::place_of(text, self.at, raw.floor() as usize))
        };
        let whole = cut::whole_place(text, place);
        let place = if whole.chars >= self.shown { whole } else { cut::place_of(text, self.at, self.shown) };
        self.shown = place.chars;
        self.at = place;
        Frame { chars: place.chars, bytes: place.bytes, next }
    }
}

#[cfg(test)]
mod tests;
