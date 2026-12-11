//! How fast the answer that is being written comes into view, as data: `Pacer` is told when text arrived and says how much of it is in view at a
//! moment. It reads no clock and draws nothing, so the shapes in which an agent's words arrive are tables in its tests.
//!
//! What the eye should get is a flow at a steady, readable speed, however the words arrive. An agent's text comes in pieces with pauses and sudden
//! walls between them (the study of 400 logs, `measure/arrivals.tsv`: a median piece of 18 characters, one in ten of 93 or more, a gap of 48 ms at
//! the median and 409 ms or more one time in ten; the captured wires of the thirteen agents run from a token at a time to one piece of 15,000
//! characters). Shown as they come, a pause is followed by a wall that is on the screen in one frame and the list jumps by what it holds. The pacer
//! keeps a speed and changes it gently:
//!
//! - the floor of the speed is `BASE_CPS`, 38 words a second: a piece that is small comes into view at that speed, and a stream of such pieces
//!   that is slower than that is shown as it comes (nothing is made up, a pause is a pause);
//! - every piece is DUE in view `SOFT_LAG_MS` after it came, and a little later when it came in a wall (the characters that came within `BURST_MS`
//!   of it, at `COMFORT_CPS`), never more than `DRAIN_MS` in all; the speed is the least that keeps every due time, so a wall of 4,000 characters
//!   flows into view at one speed for about a second and a half, and a stream that is faster than the floor is shown at its own speed, a fifth of a
//!   second behind (the lag that makes the flow even where the pieces are not);
//! - the speed changes by at most `SPEED_UP` and `SPEED_DOWN` characters a second each second, so that no frame is a jump in the speed;
//! - when the turn ends, or something else follows the answer, what is left comes into view within `FLUSH_MS`, whatever the due times were;
//! - what is shown changes at most once in `STEP_MS` (29 steps in a second) and only by whole words, so that a half word never flashes (the rest
//!   of a word that the stream stopped in is waited for for as long as `HOLD_MS`, and not at all when the turn is over);
//! - a step lets in a line of what is waiting, or a few when many lines wait (`by_lines`): a code block, a table or a list is a column of short
//!   lines, and as many characters of it as of a paragraph would show the whole block in one frame and push the page by its height;
//! - and no step adds more than `LUNGE` steps of the speed (at least `LEAST_STEP` characters): the lines take fewer characters than the speed gives them,
//!   and what that left due is shown over a few steps at the next long line, not in one (`by_step`).
//!
//! A text that is not an extension of the one the pacer knows (`extends`) is a new answer: the caller begins a pace again.

use super::cut;
use std::collections::VecDeque;
use std::hash::{Hash, Hasher};

/// What is shown changes at most this often (milliseconds): 34 is 29 steps in a second, and the frames in between show the same words.
pub const STEP_MS: u64 = 34;
/// The floor of the speed, in characters a second: 38 words a second of six characters (a word and the space after it). A piece that is small
/// is in view at this speed, so a slow stream is shown as it comes.
pub const BASE_CPS: f64 = 228.0;
/// How long after it came a piece is due in view at the latest (milliseconds), when it came alone: the fifth of a second that makes a flow of
/// uneven pieces even.
pub const SOFT_LAG_MS: f64 = 200.0;
/// How many characters a second a wall of words may be let into view at when it is a wall: what is due later by the size of the wall over this
/// (the characters that came within `BURST_MS`). 2,500 is 400 words a second, the speed of a page that is leafed through.
pub const COMFORT_CPS: f64 = 2500.0;
/// The most time any piece is given to come into view (milliseconds): a backlog is drained in this and a step.
pub const DRAIN_MS: f64 = 1500.0;
/// The characters that came within this time of a piece are the wall that it is a part of (milliseconds).
pub const BURST_MS: f64 = 120.0;
/// The most the speed rises, in characters a second each second.
pub const SPEED_UP: f64 = 40_000.0;
/// The most the speed falls, in characters a second each second.
pub const SPEED_DOWN: f64 = 20_000.0;
/// How long the end of a turn is given to show what is left: all is in view this long after the end, and a step.
pub const FLUSH_MS: u64 = 250;
/// How long the rest of a word that the stream stopped in is waited for before it is shown as it is. The rest is nearly always the next piece, and a stop of a few hundred
/// milliseconds is a pause of the stream (one in ten gaps is 409 ms or more): the word that was cut in two stood in view as half of itself for the whole pause, and then
/// grew. A stream that really stopped is left with its last word whole, and after this it is shown as it is, so that a word that has no end is never held for ever.
pub const HOLD_MS: u64 = 1500;
/// How much of the first piece of an answer is in view as it comes: about the first words. A row with nothing in it is never drawn, and what brings the row in is its own rise.
pub const FIRST_CHARS: usize = 24;
/// The step of the model's own clock (milliseconds): a frame is as many of these as it holds, so that the speed does not depend on how often frames are drawn.
const SUB_MS: f64 = 4.0;
/// The most line breaks that one step lets into view, however many lines wait: a column of lines that is long is let in at this many to a step at most (150 lines a second).
pub const MOST_BREAKS: usize = 5;
/// How many steps the lines that wait are let in over, so that a backlog of lines is in view in the drain time: a line to a step up to this many lines, and more to a step beyond.
const DRAIN_STEPS: usize = (DRAIN_MS / STEP_MS as f64) as usize;
/// How many steps of the speed one step may add at the most. Lines that are let in a few to a step (`by_lines`) take fewer characters than the speed gives them, and what is
/// due at the next long line came all at once in one step, 244 characters (three lines of the pane) in the frame recording of a wall of sections: it comes over a few steps.
const LUNGE: f64 = 1.5;
/// The fewest characters that one step may add, whatever the speed is: about two lines of a wide pane.
const LEAST_STEP: usize = 120;

/// A piece of words that came: the text up to it, and the time by which it is due in view.
#[derive(Clone, Copy, Debug)]
struct Due {
    through: usize,
    at: f64,
}

/// What to draw at a moment, and when to ask again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    /// How many characters of the text are shown.
    pub chars: usize,
    /// The same, as the byte place where the text is cut.
    pub bytes: usize,
    /// The time, in milliseconds, of the next frame that shows something else; none when nothing will, until something arrives or the turn ends.
    pub next: Option<u64>,
}

/// The pace of one answer that is being written.
#[derive(Clone, Debug)]
pub struct Pacer {
    /// Characters that came, in all.
    arrived: usize,
    /// How much is in view, in characters, as a number with a fraction: a slow speed moves it between two steps.
    pos: f64,
    /// What `pos` was at the start of the step of the grid that the last frame was made for: what a frame shows, so that two frames in one step show the same.
    seen: f64,
    /// The speed now, in characters a second.
    speed: f64,
    /// The time, in milliseconds, that the model has been moved to.
    clock: f64,
    /// The pieces that are not in view yet, with their due times; the text up to each rises along the list.
    dues: VecDeque<Due>,
    /// The pieces that came in the last `BURST_MS`: the time and the characters.
    recent: VecDeque<(f64, usize)>,
    /// When the last piece came.
    last_at: u64,
    /// What was shown by the last frame: it never goes back.
    shown: usize,
    /// Where `shown` ends in the text, in both counts: the next cut is looked for from there, so that a frame walks the words that came
    /// since and not the whole answer. A hint only: it is left when it does not fit the text (`cut::place_of`).
    at: cut::Place,
    /// The end of the turn: the time by which all is in view.
    ending: Option<f64>,
    /// The step of the grid of `STEP_MS` that `seen` is for.
    slot: Option<u64>,
    /// What the pacer knows of the text: its length in bytes and a hash of it, so that a text that is not an extension of it is seen (`extends`).
    known: (usize, u64),
}

fn fingerprint(text: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

impl Pacer {
    /// An answer of which `shown` characters are in view already (and all that came, so nothing waits), at `now`.
    pub fn begin(now: u64, shown: usize) -> Pacer {
        Pacer {
            arrived: shown,
            pos: shown as f64,
            seen: shown as f64,
            speed: BASE_CPS,
            clock: now as f64,
            dues: VecDeque::new(),
            recent: VecDeque::new(),
            last_at: now,
            shown,
            at: cut::Place::START,
            ending: None,
            slot: None,
            known: (0, 0),
        }
    }

    /// Whether `text` is the text that the pacer knows with more after it: a text that is not (it was cut, or it is another) is a new answer.
    pub fn extends(&self, text: &str) -> bool {
        let (bytes, hash) = self.known;
        bytes == 0 || (text.len() >= bytes && text.is_char_boundary(bytes) && fingerprint(&text[..bytes]) == hash)
    }

    /// The text now is `text` (all that came), at `now`: what is more than there was is a piece, and comes into view at the speed that keeps its due time.
    pub fn arrive(&mut self, now: u64, text: &str) {
        let total = cut::chars_of(text);
        if total <= self.arrived {
            return;
        }
        let first = self.arrived == 0 && self.shown == 0;
        let at = (now as f64).max(self.clock);
        self.advance(at);
        let more = total - self.arrived;
        self.recent.push_back((at, more));
        while self.recent.front().is_some_and(|&(when, _)| when + BURST_MS < at) {
            self.recent.pop_front();
        }
        let wall: usize = self.recent.iter().map(|&(_, chars)| chars).sum();
        // Never before the piece that came ahead of it: a few small pieces that follow a wall are shown at the speed that the wall is, not by a rush of their own.
        let own = at + (SOFT_LAG_MS + wall as f64 * 1000.0 / COMFORT_CPS).min(DRAIN_MS);
        let due = self.dues.back().map_or(own, |last| own.max(last.at));
        self.dues.push_back(Due { through: total, at: due });
        self.arrived = total;
        self.last_at = now;
        if first {
            // The first words are in view as they come, though the row is not wider than they are.
            self.pos = self.pos.max(total.min(FIRST_CHARS) as f64);
            self.seen = self.pos;
        }
        self.known = (text.len(), fingerprint(text));
    }

    /// The turn is over, or something else follows the answer: what is left comes into view within `FLUSH_MS` of now.
    pub fn end(&mut self, now: u64) {
        if self.ending.is_none() {
            self.advance(now as f64);
            // The model may be ahead of the view where the lines were let in a few to a step (`by_lines`): the flush begins from what is in view, so that it is not a jump.
            self.pos = self.pos.min(self.shown as f64);
            self.seen = self.seen.min(self.pos);
            self.slot = None;
            self.ending = Some(self.clock + FLUSH_MS as f64);
        }
    }

    /// The end of the pace at once, for a reader who is not looking (a window that is not shown, a reader away from the end): all that came is in view in the next step.
    pub fn end_at_once(&mut self, now: u64) {
        self.advance(now as f64);
        self.ending = Some(self.clock);
        self.pos = self.arrived as f64;
        self.speed = BASE_CPS;
        self.dues.clear();
        self.slot = None;
    }

    /// How many characters came, in all.
    pub fn arrived(&self) -> usize {
        self.arrived
    }

    /// Whether `end` was called.
    pub fn is_ending(&self) -> bool {
        self.ending.is_some()
    }

    /// What the text has of its characters that is not in view yet, as it was at the last frame.
    #[cfg(test)]
    pub fn waiting(&self) -> usize {
        self.arrived.saturating_sub(self.shown)
    }

    /// The speed now, in characters a second: for the tests.
    #[cfg(test)]
    pub fn speed(&self) -> f64 {
        self.speed
    }

    /// Moves the model to `to` (milliseconds), in steps of `SUB_MS`.
    fn advance(&mut self, to: f64) {
        while self.clock < to - 1e-9 {
            let dt = (to - self.clock).min(SUB_MS);
            self.clock += dt;
            let backlog = self.arrived as f64 - self.pos;
            if backlog <= 1e-9 {
                self.speed = BASE_CPS;
                self.dues.clear();
                continue;
            }
            // The least speed at which every piece that is not in view is in view by its due time; after the end of the turn, all of it by the end's time.
            let mut need = 0.0f64;
            let ending = self.ending;
            if let Some(by) = ending {
                if self.clock >= by {
                    self.pos = self.arrived as f64;
                    self.speed = BASE_CPS;
                    continue;
                }
                need = backlog * 1000.0 / (by - self.clock).max(dt);
                self.speed = self.speed.max(need);
            } else {
                while self.dues.front().is_some_and(|front| front.through as f64 <= self.pos) {
                    self.dues.pop_front();
                }
                for piece in &self.dues {
                    need = need.max((piece.through as f64 - self.pos) * 1000.0 / (piece.at - self.clock).max(dt));
                }
                let target = need.max(BASE_CPS);
                self.speed = if target > self.speed {
                    (self.speed + SPEED_UP * dt / 1000.0).min(target)
                } else {
                    (self.speed - SPEED_DOWN * dt / 1000.0).max(target)
                };
            }
            self.pos = (self.pos + self.speed * dt / 1000.0).min(self.arrived as f64);
        }
    }

    /// What is in view at `now`, of `text` (all that came). The moments are the steps of a grid of `STEP_MS`: two frames in one step show the
    /// same, so what is shown changes at most 29 times a second whatever the frame rate is.
    pub fn show(&mut self, now: u64, text: &str) -> Frame {
        let slot = now - now % STEP_MS;
        if self.slot != Some(slot) {
            self.advance(slot as f64);
            self.seen = self.pos;
            self.slot = Some(slot);
        }
        let raw = self.seen;
        let mut next = None;
        let place = if raw + 1e-6 >= self.arrived as f64 {
            // All that came is due. The end of the text may be the middle of a word when the stream stopped in one (`may_go_on`): it waits for its rest a
            // moment, unless the turn is over. A word that a mark ends is whole.
            let all = cut::place_of(text, self.at, self.arrived);
            let holds_until = self.last_at + HOLD_MS;
            if self.ending.is_none() && cut::may_go_on(text) && slot < holds_until {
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
            next = Some(slot + STEP_MS);
            cut::snap_place(text, cut::place_of(text, self.at, raw.floor() as usize))
        };
        let (place, held_back) = self.by_lines(text, place);
        let (place, spread) = self.by_step(text, place);
        if held_back || spread {
            next = Some(slot + STEP_MS);
        }
        let whole = cut::whole_place(text, place);
        let place = if whole.chars >= self.shown { whole } else { cut::place_of(text, self.at, self.shown) };
        self.shown = place.chars;
        self.at = place;
        Frame { chars: place.chars, bytes: place.bytes, next }
    }

    /// `place`, the end of what is to be in view now, cut back to the end of a line when it is more than a line or a few lines further than what is in view, and whether it was.
    /// The lines that wait are let in over `DRAIN_STEPS` at the most, a line to a step when they are not many, and not more than `MOST_BREAKS` to a step. A turn that is over is
    /// not held to lines: what is left is in view by its flush.
    fn by_lines(&self, text: &str, place: cut::Place) -> (cut::Place, bool) {
        if self.ending.is_some() {
            return (place, false);
        }
        let from = cut::place_of(text, self.at, self.shown);
        let (Some(rest), limit) = (text.get(from.bytes..), place.bytes.saturating_sub(from.bytes)) else { return (place, false) };
        if !rest[..limit.min(rest.len())].contains('\n') {
            return (place, false);
        }
        let waiting = line_ends(rest).take(DRAIN_STEPS * MOST_BREAKS + 1).count();
        let allowed = waiting.div_ceil(DRAIN_STEPS).clamp(1, MOST_BREAKS);
        let mut inside = line_ends(rest).take_while(|&end| end <= limit);
        let (Some(end), Some(_)) = (inside.nth(allowed - 1), inside.next()) else { return (place, false) };
        (cut::place_of(text, from, from.chars + cut::chars_of(&rest[..end])), true)
    }

    /// `place`, cut back to a word so that it is no more than `LUNGE` steps of the speed (and at least `LEAST_STEP` characters) beyond what is in view, and whether it was. A turn
    /// that is over is not held: what is left is in view by its flush.
    fn by_step(&self, text: &str, place: cut::Place) -> (cut::Place, bool) {
        if self.ending.is_some() {
            return (place, false);
        }
        let most = ((self.speed * STEP_MS as f64 / 1000.0 * LUNGE).ceil() as usize).max(LEAST_STEP);
        if place.chars <= self.shown + most {
            return (place, false);
        }
        (cut::snap_place(text, cut::place_of(text, self.at, self.shown + most)), true)
    }
}

/// The places in `text` after each line: after a run of line breaks, so that a blank line is no line of its own.
fn line_ends(text: &str) -> impl Iterator<Item = usize> + '_ {
    let bytes = text.as_bytes();
    text.match_indices('\n').map(|(at, _)| at + 1).filter(move |&end| bytes.get(end) != Some(&b'\n'))
}

#[cfg(test)]
mod tests;
