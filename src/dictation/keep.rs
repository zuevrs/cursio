//! The sound of ONE dictation that failed, held in memory for a short while so that the person can ask to have it heard again on this computer.
//!
//! This is what is kept and the rules it is kept by. How the window shows it and where the words go is `voice.rs`, `shell/dictation_retry.rs` and `chat_ui/dictation_bar.rs`.
//!
//! - It is the person's choice and is off until they make it (`[voice] keep_failed`). A talk that begins while it is off keeps nothing, and turning it off lets go of what is held.
//! - It is in memory only. This never writes it to a file, sends it to a server, puts it in a message or a draft, or prints it: no line here prints a sample, and `Debug` says how many
//!   there are and never what they are. The system's recognizer, which may use a server, is never asked to hear it again; only the recognizer that runs on this computer is, once it is
//!   checked (`again.rs`). That recognizer is a program that reads a file, so it is given the sound in a private folder for the length of one run, and the folder is removed when the run ends
//!   (`speech::local::engine`): that is the one place the sound is on a disk, and only while a person's `Retry` is being answered.
//! - There is one: the newest failed talk. A new talk, or a new failure, lets go of the one before.
//! - It is bounded in size (`MOST`, a minute of sound) and in time: `KEPT_FOR` from the FIRST failure, by a clock that goes on while the computer sleeps and that nothing a retry does can move,
//!   so that a retry that fails keeps it no longer.
//! - It is let go of, and its buffer overwritten, on success, on `Discard`, when a new talk begins, when the setting is turned off, when the Thread it was for changes its account or is closed,
//!   and when the window closes.

use super::{Stage, tidy};
use crate::speech::local::audio::RATE;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

/// How long a failed talk's sound is held, from its first failure.
pub const KEPT_FOR: Duration = Duration::from_secs(120);

/// The most sound that is held, in samples: a minute, which is what the engine that hears it again takes at once (`engine::Limits`) and a little more than a talk can be (`dictation::LONGEST`).
pub const MOST: usize = 60 * RATE as usize;

/// A reading of the two clocks. The steady one does not count the time that the computer sleeps and the wall one does, so the time since a moment is the longer of what they say: a sound that
/// was kept before a sleep is not kept a minute longer for it.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    steady: Instant,
    wall: SystemTime,
}

impl Moment {
    pub fn now() -> Moment {
        Moment { steady: Instant::now(), wall: SystemTime::now() }
    }

    /// How long since `earlier`, or none where the wall clock says that it is before it: a clock that went back is not believed, and what is kept by it is let go of.
    fn since(self, earlier: Moment) -> Option<Duration> {
        let steady = self.steady.saturating_duration_since(earlier.steady);
        let wall = self.wall.duration_since(earlier.wall).ok()?;
        Some(steady.max(wall))
    }

    /// A moment `by` later on both clocks.
    #[cfg(test)]
    pub fn later(self, by: Duration) -> Moment {
        Moment { steady: self.steady + by, wall: self.wall + by }
    }

    /// A moment `by` later on the wall clock alone: the computer slept for that long.
    #[cfg(test)]
    pub fn slept(self, by: Duration) -> Moment {
        Moment { steady: self.steady, wall: self.wall + by }
    }

    /// A moment `by` earlier on the wall clock alone: somebody set the clock back.
    #[cfg(test)]
    pub fn set_back(self, by: Duration) -> Moment {
        Moment { steady: self.steady, wall: self.wall - by }
    }
}

/// Samples of a person's voice, 16 kHz and mono, overwritten when they are dropped so that a freed buffer does not keep them. (The overwrite is as far as a program goes: it does not reach a copy
/// that the system made of memory itself.)
#[derive(Clone, Default)]
pub struct Sound(Vec<i16>);

impl Sound {
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn samples(&self) -> &[i16] {
        &self.0
    }

    /// Overwrites every sample, so that none is left where the buffer was.
    pub fn wipe(&mut self) {
        self.0.fill(0);
        // The buffer is about to be given back and nothing reads it: without this the compiler may leave the writes out.
        std::hint::black_box(&mut self.0);
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        self.wipe();
    }
}

impl fmt::Debug for Sound {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct(stringify!(Sound)).field("samples", &self.0.len()).finish()
    }
}

/// What turns sound of any rate into samples of `RATE`: each sample that is kept is the mean of the stretch of the input that it stands for, which is a plain low-pass, so that what lies above
/// half of the new rate is not folded back into the voice.
struct Squeeze {
    rate: f64,
    /// How many input samples one output sample stands for.
    step: f64,
    /// How much of the sample that is being made has been taken in, in input samples, and the sum of it.
    taken: f64,
    sum: f64,
}

impl Squeeze {
    fn new(rate: f64) -> Squeeze {
        Squeeze { rate, step: rate / f64::from(RATE), taken: 0.0, sum: 0.0 }
    }

    fn feed(&mut self, block: &[f32], mut put: impl FnMut(i16)) {
        for sample in block {
            let sample = f64::from(*sample);
            // How much of this input sample is not yet in an output sample.
            let mut left = 1.0;
            while left > 0.0 {
                let room = self.step - self.taken;
                if left < room {
                    self.sum += sample * left;
                    self.taken += left;
                    break;
                }
                self.sum += sample * room;
                left -= room;
                put(((self.sum / self.step).clamp(-1.0, 1.0) * f64::from(i16::MAX)).round() as i16);
                self.sum = 0.0;
                self.taken = 0.0;
            }
        }
    }
}

struct Tapped {
    sound: Sound,
    squeeze: Option<Squeeze>,
}

/// The sound of the talk that is going on, which the microphone's thread puts in and the window takes out when the talk is over. It holds at most `MOST` samples: what comes after them is not kept.
#[derive(Clone)]
pub struct Tap(Arc<Mutex<Tapped>>);

impl Default for Tap {
    fn default() -> Tap {
        // The room is taken once, so that growing never leaves a copy of the voice in memory that was given back.
        Tap(Arc::new(Mutex::new(Tapped { sound: Sound(Vec::with_capacity(MOST)), squeeze: None })))
    }
}

impl fmt::Debug for Tap {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let held = self.0.lock().unwrap_or_else(PoisonError::into_inner).sound.len();
        out.debug_struct(stringify!(Tap)).field("samples", &held).finish()
    }
}

impl Tap {
    /// A block of the first channel of the microphone, `rate` samples to the second, from -1 to 1.
    pub fn push(&self, rate: f64, block: &[f32]) {
        if !rate.is_finite() || rate < 1.0 {
            return;
        }
        let mut tapped = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let Tapped { sound, squeeze } = &mut *tapped;
        // A microphone that changes its rate in the middle of a talk (another one was plugged in) goes on with the new rate.
        if squeeze.as_ref().is_none_or(|held| held.rate != rate) {
            *squeeze = Some(Squeeze::new(rate));
        }
        let Some(squeeze) = squeeze else { return };
        squeeze.feed(block, |sample| {
            if sound.0.len() < MOST {
                sound.0.push(sample);
            }
        });
    }

    /// The sound so far, which is the tap's no more.
    pub fn take(&self) -> Sound {
        let mut tapped = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        tapped.squeeze = None;
        std::mem::take(&mut tapped.sound)
    }
}

/// What a retry is given: the sound to hear, the language of the talk, and the number that its answer must come back under.
#[derive(Debug)]
pub struct Run {
    pub id: u64,
    pub sound: Sound,
    pub language: String,
}

/// What came of the answer to a retry.
#[derive(Debug, PartialEq, Eq)]
pub enum Finish {
    /// The words, tidied: the sound has done what it was kept for and is let go of.
    Words(String),
    /// Nothing came of it: it can be tried again until the time is up, and the time is the same as it was.
    Again,
    /// The answer is not for this sound (it was let go of, or another run took its place) or came after the time was up: it is dropped.
    Stale,
}

enum State {
    /// It can be heard again: `Retry` is offered.
    Ready,
    /// It is being heard again, under this number.
    Running(u64),
    /// It cannot be heard again here: only `Discard` is left, and no sound is kept.
    Cannot,
}

/// One failed talk: its sound, when it first failed and what the strip says of it.
pub struct Failed {
    sound: Sound,
    first: Moment,
    language: String,
    /// What the strip says under its title: why the talk failed, then why a try did not work.
    note: String,
    state: State,
    runs: u64,
}

impl fmt::Debug for Failed {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = match self.state {
            State::Ready => "ready",
            State::Running(_) => "running",
            State::Cannot => "cannot",
        };
        out.debug_struct(stringify!(Failed)).field("state", &format_args!("{state}")).field("samples", &self.sound.len()).finish()
    }
}

impl Failed {
    /// A talk failed at `now`, for `why`. `usable` says whether the recognizer on this computer can hear it again: where it cannot, no sound is kept (what would it be kept for) and the strip says why.
    pub fn new(sound: Sound, language: String, why: &str, now: Moment, usable: Result<(), String>) -> Failed {
        match usable {
            Ok(()) => Failed { sound, first: now, language, note: why.to_string(), state: State::Ready, runs: 0 },
            Err(reason) => Failed { sound: Sound::default(), first: now, language, note: cannot(&reason), state: State::Cannot, runs: 0 },
        }
    }

    /// Where it is and what is said of it, for the strip over the field.
    pub fn face(&self) -> (Stage, &str) {
        match self.state {
            State::Ready => (Stage::Retry, &self.note),
            State::Running(_) => (Stage::Retrying, ""),
            State::Cannot => (Stage::NoRetry, &self.note),
        }
    }

    /// Whether a run is going on for it.
    pub fn running(&self) -> bool {
        matches!(self.state, State::Running(_))
    }

    /// Whether the time is up at `now`.
    pub fn expired(&self, now: Moment) -> bool {
        now.since(self.first).is_none_or(|elapsed| elapsed >= KEPT_FOR)
    }

    /// `Retry` was pressed at `now`. Nothing is run for a sound whose time is up or that is being heard already; where the recognizer is not usable any more the sound is let go of, and the strip says so.
    pub fn begin(&mut self, now: Moment, usable: Result<(), String>) -> Option<Run> {
        if self.expired(now) || !matches!(self.state, State::Ready) {
            return None;
        }
        if let Err(reason) = usable {
            self.give_up(reason);
            return None;
        }
        self.runs += 1;
        self.state = State::Running(self.runs);
        Some(Run { id: self.runs, sound: self.sound.clone(), language: self.language.clone() })
    }

    /// The answer of run `id` came at `now`. Whatever it was, the time that began at the first failure is not moved.
    pub fn finish(&mut self, id: u64, outcome: Result<String, String>, now: Moment) -> Finish {
        if !matches!(self.state, State::Running(run) if run == id) || self.expired(now) {
            return Finish::Stale;
        }
        match outcome {
            Ok(words) => {
                let words = tidy(&words);
                if words.is_empty() {
                    self.state = State::Ready;
                    self.note = tr!("Nothing was heard").to_string();
                    return Finish::Again;
                }
                Finish::Words(words)
            }
            Err(why) => {
                self.state = State::Ready;
                self.note = tr_f!("Could not hear it again: {}", why);
                Finish::Again
            }
        }
    }

    /// The recognizer is not there: no sound is kept for it, and the strip says why.
    fn give_up(&mut self, reason: String) {
        self.sound = Sound::default();
        self.state = State::Cannot;
        self.note = cannot(&reason);
    }
}

/// What the strip says where there is no way to hear the sound again, after the reason that the recognizer gave.
fn cannot(reason: &str) -> String {
    tr_f!("It cannot be heard again here: {}", reason)
}

/// Whether a failure is one that hearing the sound again could mend: that nothing was said is not.
pub fn retryable(why: &str) -> bool {
    crate::speech::Trouble::told(why) != crate::speech::Trouble::NoSpeech
}

#[cfg(test)]
mod tests;
