//! One capture, in order: what a recognizer tells goes in, and what the conversation is told comes out. Nothing here waits, reads the clock or touches the system: the time is given with each
//! step, so that a test of a minute is a test of no time.
//!
//! What the conversation is told, whatever the recognizer does:
//! - words, as one text that grows (`Heard::Words` is all that has been heard of the talk, final phrases and the one in progress), told when it changes;
//! - at most one last word, `Said` or `Failed`, and nothing after it: a second final, a repeat of a phrase, a callback that comes late and one that was meant for another capture are let go
//!   and counted (`ignored`);
//! - what is in progress is never made final: a phrase that the recognizer did not finish is shown while it is being said and is not in what is said at the end;
//! - the time that a recognizer is given to begin, to give its last words and to be at all is kept, and what runs out is a failure that says which, and not words that were not heard;
//! - a microphone that goes away from under a talk that is still listened to is told once, as that (`take_lost`), and nothing of the talk is told after it: what was half heard is no message. The
//!   phrases that were already final are the person's and are not lost with it: they go before it, once, as the last words of the talk (`take_said_before_loss`), and the phrase that was in
//!   progress goes with nothing.
//!
//! The end of a talk is not the moment that it is asked for. The microphone stays open for a moment after (`Limits::tail`), and a little longer for as long as the levels say that a person is
//! still speaking (`Limits::most_tail`), so that the end of a word, or of a second phrase that begins as the first is let go of, is not cut off; the recognizer is asked for its last words when
//! that is over (`last_words_due`). It is the tail that the Mac's adapter keeps (`voice::turns::SenseMic`), read from the same levels by the same reader (`Talking`). A talk that has stood still
//! (`Limits::settled`: no voice in its levels and no change in its words for that long) has no end of a word to wait for, and is asked for its last words the moment that it is asked to end.

use super::provider::{Event, Stamped};
use super::trouble::{Slow, Trouble};
use crate::speech::Heard;
use crate::voice::turns::Talking;
use std::time::{Duration, Instant};

/// The times of a capture.
#[derive(Clone, Debug)]
pub struct Limits {
    /// From opening to the recognizer saying that it listens.
    pub start: Duration,
    /// From the ask for the last words to the last words. The conversation counts its own wait for them (`Timing::finalize`) from the same ask, and this is less than it, so that what is told is why,
    /// and not that time ran out. The tail below is part of it: the recognizer is asked when the tail is over, and has what is left.
    pub finish: Duration,
    /// From opening to the end, whatever happens: no capture outlives it.
    pub whole: Duration,
    /// The shortest time between two levels that are told.
    pub level_every: Duration,
    /// How long the microphone of a talk stays open after it was asked for its last words, at the least: a person lets go of the key a moment before they have done, and the sound of the time
    /// between is part of what is recognized.
    pub tail: Duration,
    /// The most that it is kept open, when a person's sound is still coming in it. A small part of `finish`, because that is counted from the ask and the recognizer needs most of it.
    pub most_tail: Duration,
    /// How long a talk has to have stood still, in its levels and in its words, for it to have no tail: no voice in the levels, which come, and no change in the words, which were shown. The Mac's
    /// adapter has the same number (`voice::turns::SenseMic`).
    pub settled: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            start: Duration::from_secs(8),
            finish: Duration::from_millis(2500),
            whole: Duration::from_secs(70),
            level_every: Duration::from_millis(60),
            tail: Duration::from_millis(250),
            most_tail: Duration::from_millis(700),
            settled: Duration::from_millis(1500),
        }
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
    /// The recognizer was asked for its last words, once: it is not asked again.
    recognizer_asked: bool,
    /// The final phrases, in the order that they were said.
    finals: Vec<String>,
    /// Where the final phrases that were taken stood: a phrase that says it stands at one of them is a repeat.
    taken: Vec<u64>,
    /// The phrase that is being said.
    live: String,
    /// The words that were told last.
    told: String,
    /// When the words that were told last were told: a talk whose words stand still has no word on its way.
    words_at: Option<Instant>,
    last_level: Option<Instant>,
    /// A person's own sound in the levels that were told: the end of a talk waits for it, for a moment.
    talking: Talking,
    /// Why the capture ended as a microphone that went from under it, until it is taken (`take_lost`).
    lost: Option<String>,
    /// What the talk had said in full when its microphone went, until it is taken (`take_said_before_loss`).
    said_before_loss: Option<String>,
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
            recognizer_asked: false,
            finals: Vec::new(),
            taken: Vec::new(),
            live: String::new(),
            told: String::new(),
            words_at: None,
            last_level: None,
            talking: Talking::default(),
            lost: None,
            said_before_loss: None,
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

    /// The last words are asked for by the window. True the first time; a second ask changes nothing. The recognizer is not asked yet: its microphone stays open for the tail of the talk
    /// (`last_words_due`), and what it says meanwhile is taken in as it was before.
    pub fn finishing(&mut self, now: Instant) -> bool {
        if matches!(self.phase, Phase::Opening | Phase::Listening) {
            self.phase = Phase::Finishing;
            self.asked_to_finish = Some(now);
            true
        } else {
            false
        }
    }

    /// Whether the recognizer is to be asked for its last words now: the talk was asked to end and its tail is over. The tail is a moment at the least (`Limits::tail`), a little longer for as long
    /// as a person's sound is still coming in the levels, and never longer than the most (`Limits::most_tail`); a microphone that gives no levels is not waited for. A talk that has stood still has no
    /// tail (`settled`). True once, and never for a capture that is over. It is asked after `step`, so that the end of the talk is told from the sound that is heard now and not from the sound of a
    /// beat ago.
    pub fn last_words_due(&mut self, now: Instant) -> bool {
        if self.phase != Phase::Finishing || self.recognizer_asked {
            return false;
        }
        let Some(asked) = self.asked_to_finish else { return false };
        let waited = now.saturating_duration_since(asked);
        let over = self.settled(now) || waited >= self.limits.most_tail || (waited >= self.limits.tail && !self.talking.speaking(now));
        self.recognizer_asked = over;
        over
    }

    /// Whether the talk has stood still: levels are coming in and say that nobody has spoken for `Limits::settled`, and the words have not changed for as long. A talk with no words is not one that has
    /// (the end of a first word may be on its way), and neither is one whose microphone gives no levels (nothing is known of what it hears).
    fn settled(&self, now: Instant) -> bool {
        self.talking.has_levels(now)
            && !self.talking.heard_within(now, self.limits.settled)
            && self.words_at.is_some_and(|at| now.saturating_duration_since(at) >= self.limits.settled)
    }

    /// Why the capture is over as a microphone that went from under a talk that was still listened to: told once, and nothing is told by the capture after it.
    pub fn take_lost(&mut self) -> Option<String> {
        self.lost.take()
    }

    /// The phrases that were final when the microphone went from under a talk that was still listened to, as one text: they are the last words of the talk, told once before the loss, and the
    /// phrase that was in progress is not in them. None where the talk was asked to end (it ends as it would have, `gone`), where nothing was final, and once it is taken.
    pub fn take_said_before_loss(&mut self) -> Option<String> {
        self.said_before_loss.take()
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
                    self.tell_words(now, &mut out);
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
                    self.tell_words(now, &mut out);
                }
                Event::Level(level) => self.tell_level(now, level, &mut out),
                Event::Ended => self.ended(&mut out),
                Event::Trouble(Trouble::DeviceLost) => self.gone(&mut out),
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

    fn tell_words(&mut self, now: Instant, out: &mut Vec<Heard>) {
        let text = self.heard_so_far();
        if !text.is_empty() && text != self.told {
            self.told.clone_from(&text);
            self.words_at = Some(now);
            out.push(Heard::Words(text));
        }
    }

    fn tell_level(&mut self, now: Instant, level: f32, out: &mut Vec<Heard>) {
        if !level.is_finite() || self.last_level.is_some_and(|at| now.saturating_duration_since(at) < self.limits.level_every) {
            return;
        }
        self.last_level = Some(now);
        let level = level.clamp(0.0, 1.0);
        // The levels that are told are the frames that the end of a talk is read from, about as often as the Mac's microphone gives them.
        self.talking.feed(level, now);
        out.push(Heard::Level(level));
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

    /// The microphone went away from under the recognizer (unplugged, turned off, or the default input changed). It is not a failure of the recognizer and not a quiet room, and it is told once, as
    /// what it is (`take_lost`): what was half heard is dropped with the capture and never made a message. A talk that was asked to end, and whose every phrase was already final, was said in full
    /// before the microphone went, and ends as it would if the recognizer had: the end of a talk is no loss of what was said. One with a phrase still in progress, or none, is lost with it.
    /// A talk that was not asked to end (the key is still down) keeps the phrases that were already final, whether or not one was in progress: the microphone going is no end of them, and they are
    /// the talk's last words, told before the loss (`take_said_before_loss`) so that the conversation keeps them, once. What was in progress is never in them.
    fn gone(&mut self, out: &mut Vec<Heard>) {
        if self.phase == Phase::Finishing && self.live.is_empty() && !self.finals.is_empty() {
            return self.ended(out);
        }
        let said = self.finals.join(" ");
        self.said_before_loss = (self.phase == Phase::Listening && !said.is_empty()).then_some(said);
        self.phase = Phase::Done;
        self.lost = Some(Trouble::DeviceLost.say());
    }
}
