//! One capture, in order: what a recognizer tells goes in, and what the conversation is told comes out. Nothing here waits, reads the clock or touches the system: the time is given with each
//! step, so that a test of a minute is a test of no time.
//!
//! What the conversation is told, whatever the recognizer does:
//! - words, as one text that grows (`Heard::Words` is all that has been heard of the talk, final phrases and the one in progress), told when it changes;
//! - at most one last word, `Said` or `Failed`, and nothing after it: a second final, a repeat of a phrase, a callback that comes late and one that was meant for another capture are let go
//!   and counted (`ignored`);
//! - what is in progress is never made final: a phrase that the recognizer did not finish is shown while it is being said and is not in what is said at the end;
//! - the time that a recognizer is given to begin, to give its last words and to be at all is kept, and what runs out is a failure that says which, and not words that were not heard.

use super::provider::{Event, Stamped};
use super::trouble::{Slow, Trouble};
use crate::speech::Heard;
use std::time::{Duration, Instant};

/// The times of a capture.
#[derive(Clone, Debug)]
pub struct Limits {
    /// From opening to the recognizer saying that it listens.
    pub start: Duration,
    /// From the request for the last words to the last words. Less than the conversation's own wait for them, so that what is told is why, and not that time ran out.
    pub finish: Duration,
    /// From opening to the end, whatever happens: no capture outlives it.
    pub whole: Duration,
    /// The shortest time between two levels that are told.
    pub level_every: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { start: Duration::from_secs(8), finish: Duration::from_millis(2500), whole: Duration::from_secs(70), level_every: Duration::from_millis(60) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// Opened, and the recognizer has not said that it listens.
    Opening,
    Listening,
    /// The last words were asked for.
    Finishing,
    /// The last word was told.
    Done,
}

pub struct Capture {
    id: u64,
    limits: Limits,
    phase: Phase,
    opened: Instant,
    asked_to_finish: Option<Instant>,
    /// The final phrases, in the order that they were said.
    finals: Vec<String>,
    /// Where the final phrases that were taken stood: a phrase that says it stands at one of them is a repeat.
    taken: Vec<u64>,
    /// The phrase that is being said.
    live: String,
    /// The words that were told last.
    told: String,
    last_level: Option<Instant>,
    ignored: u32,
}

/// The words on one line, as the recognizer's spaces and line ends may have them.
fn squeezed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Capture {
    pub fn new(id: u64, limits: Limits, now: Instant) -> Capture {
        Capture {
            id,
            limits,
            phase: Phase::Opening,
            opened: now,
            asked_to_finish: None,
            finals: Vec::new(),
            taken: Vec::new(),
            live: String::new(),
            told: String::new(),
            last_level: None,
            ignored: 0,
        }
    }

    /// The last word was told: nothing more is to be asked of the recognizer.
    pub fn is_done(&self) -> bool {
        self.phase == Phase::Done
    }

    /// How many events were let go of: repeats, late ones and those of another capture.
    pub fn ignored(&self) -> u32 {
        self.ignored
    }

    /// The last words are asked for. True the first time, when the recognizer is to be asked too; a second ask changes nothing.
    pub fn finishing(&mut self, now: Instant) -> bool {
        if matches!(self.phase, Phase::Opening | Phase::Listening) {
            self.phase = Phase::Finishing;
            self.asked_to_finish = Some(now);
            true
        } else {
            false
        }
    }

    /// Takes what the recognizer told and the time, and says what the conversation is to be told.
    pub fn step(&mut self, now: Instant, events: Vec<Stamped>) -> Vec<Heard> {
        let mut out = Vec::new();
        for Stamped { capture, event } in events {
            if capture != self.id || self.phase == Phase::Done {
                self.ignored += 1;
                continue;
            }
            match event {
                Event::Listening => {
                    if self.phase == Phase::Opening {
                        self.phase = Phase::Listening;
                    } else {
                        self.ignored += 1;
                    }
                }
                Event::Hypothesis(text) => {
                    self.listens();
                    self.live = squeezed(&text);
                    self.tell_words(&mut out);
                }
                Event::Phrase { text, at } => {
                    if let Some(at) = at {
                        if self.taken.contains(&at) {
                            self.ignored += 1;
                            continue;
                        }
                        self.taken.push(at);
                    }
                    self.listens();
                    let text = squeezed(&text);
                    if !text.is_empty() {
                        self.finals.push(text);
                    }
                    self.live.clear();
                    self.tell_words(&mut out);
                }
                Event::Level(level) => self.tell_level(now, level, &mut out),
                Event::Ended => self.ended(&mut out),
                Event::Trouble(trouble) => self.fail(trouble.say(), &mut out),
            }
        }
        if self.phase != Phase::Done {
            let since = |at: Instant| now.saturating_duration_since(at);
            if self.phase == Phase::Opening && since(self.opened) >= self.limits.start {
                self.fail(Trouble::Slow(Slow::Start).say(), &mut out);
            } else if self.phase == Phase::Finishing && self.asked_to_finish.is_some_and(|at| since(at) >= self.limits.finish) {
                self.fail(Trouble::Slow(Slow::Finish).say(), &mut out);
            } else if since(self.opened) >= self.limits.whole {
                self.fail(Trouble::Slow(Slow::Whole).say(), &mut out);
            }
        }
        out
    }

    /// A recognizer that tells words listens, whether or not it said so.
    fn listens(&mut self) {
        if self.phase == Phase::Opening {
            self.phase = Phase::Listening;
        }
    }

    /// Everything that was heard of the talk: the phrases that are final and the one that is being said.
    fn heard_so_far(&self) -> String {
        let mut text = self.finals.join(" ");
        if !self.live.is_empty() {
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(&self.live);
        }
        text
    }

    fn tell_words(&mut self, out: &mut Vec<Heard>) {
        let text = self.heard_so_far();
        if !text.is_empty() && text != self.told {
            self.told.clone_from(&text);
            out.push(Heard::Words(text));
        }
    }

    fn tell_level(&mut self, now: Instant, level: f32, out: &mut Vec<Heard>) {
        if !level.is_finite() || self.last_level.is_some_and(|at| now.saturating_duration_since(at) < self.limits.level_every) {
            return;
        }
        self.last_level = Some(now);
        out.push(Heard::Level(level.clamp(0.0, 1.0)));
    }

    /// The recognizer has no more to say. What it said in final phrases is the talk. A talk that was asked for ends with what there is, even none: the conversation words what it is to
    /// do with nothing. A recognizer that ended by itself with nothing heard was only listening to quiet, which it says as the dictation does.
    fn ended(&mut self, out: &mut Vec<Heard>) {
        let text = self.finals.join(" ");
        if self.phase != Phase::Finishing && text.is_empty() {
            return self.fail(tr!("Heard nothing").to_string(), out);
        }
        self.phase = Phase::Done;
        out.push(Heard::Said(text));
    }

    fn fail(&mut self, why: String, out: &mut Vec<Heard>) {
        self.phase = Phase::Done;
        out.push(Heard::Failed(why));
    }
}
