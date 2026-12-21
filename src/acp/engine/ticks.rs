//! How often the program asks the engine for a tick. A turn draws a spinner that turns about eight times a second and a wait of a few seconds ends
//! on time, so a Thread that counts something is ticked quickly; one that waits for its person counts nothing, and is ticked once for each beat,
//! which is all that is left for it to say, and once in three seconds when it has waited for a minute (`Rest`). Every clock that the engine keeps is named
//! in `counts_time`, so a Thread that is not in it can wait as long as the person does without waking the program eight times a second for nothing.

use super::*;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};

/// How often a tick is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::acp) enum Rate {
    /// The engine counts something: a turn, a wait, a start, a hold.
    Quick,
    /// The engine waits for the person and counts nothing but the beat.
    Resting,
    /// The Thread sleeps: its agent was let go of, and the program that is left counts nothing and waits for nobody. It ticks as often as it beats, which is seldom.
    Asleep,
    /// The engine has waited for the person with nothing counted for a minute (`REST_DEEPENS_AFTER`): the beat is for a window that comes later, and a minute of nobody asking says that
    /// it is not about to, so it comes once in `BEAT_RESTED`.
    Rested,
}

impl Rate {
    /// The time between two ticks: a Thread with a keyboard draws a spinner that turns about eight times a second, one with none counts its waits at
    /// two a second, one at rest ticks as often as the beat is told, one that has rested for a minute once in `BEAT_RESTED`, and one that sleeps as often as it beats while it
    /// sleeps (`BEAT_ASLEEP`).
    pub(in crate::acp) fn every(self, interactive: bool) -> Duration {
        match self {
            Rate::Quick if interactive => Duration::from_millis(120),
            Rate::Quick => Duration::from_millis(500),
            Rate::Resting => BEAT,
            Rate::Asleep => BEAT_ASLEEP,
            Rate::Rested => BEAT_RESTED,
        }
    }
}

/// How often a Thread that has waited for its person for a minute is ticked, and so how often it beats: a window that comes later waits up to this long for the first beat, which is
/// what it asks the program for the rows by, so the rows of such a Thread come up to this much later than they did at a beat a second. The tick that comes is a beat at once (`beat_every` is
/// less), so that a tick that is a hair early by the clocks of two threads does not wait another one.
pub(in crate::acp) const BEAT_RESTED: Duration = Duration::from_secs(3);

/// How long the engine counts nothing, and waits for the person, before its beat slows to `BEAT_RESTED`. A Thread that is looked at and typed into is not at rest for this long, and one
/// that is not looked at costs the window a draw at each beat (soak: 0.9 wakeups a second for each Thread at rest).
pub(in crate::acp) const REST_DEEPENS_AFTER: Duration = Duration::from_secs(60);

/// Since when the engine has counted nothing, so that `tick_rate` can say that the rest is a minute old. It is told after every event (`Engine::note_rest`) and is as old as the first
/// event after the clocks stopped, which is at most a beat late.
#[derive(Default)]
pub(super) struct Rest {
    since: Option<Duration>,
}

impl Rest {
    /// An event is over: `counting` is whether the engine counts the time now (`Engine::counts_time`), and `now` the time of the event.
    fn note(&mut self, counting: bool, now: Duration) {
        if counting {
            self.since = None;
        } else if self.since.is_none() {
            self.since = Some(now);
        }
    }

    /// Whether the engine has counted nothing for `REST_DEEPENS_AFTER` as of `now`.
    fn is_deep(&self, now: Duration) -> bool {
        self.since.is_some_and(|since| now.saturating_sub(since) >= REST_DEEPENS_AFTER)
    }
}

/// How long the thread that looks at what the agent left running waits before its next look: `awake` while the agent is there, and the beat of a Thread that sleeps while it is not. A Thread
/// whose agent was let go of has nothing under it to look at, and what the thread waits for is the agent's return, which a look a little late does not hurt: the first look after it is
/// at the rate it always was.
pub(in crate::acp) fn leftovers_wait(awake: Duration, agent_is_up: bool) -> Duration {
    if agent_is_up { awake } else { BEAT_ASLEEP }
}

/// How much earlier than `BEAT` a beat may be told: the tick that comes a beat after the last one is a hair early by the clocks of two threads, and
/// a beat that waited for the tick after it would be told every other beat.
pub(super) const BEAT_LEEWAY: Duration = Duration::from_millis(50);

impl Engine {
    /// How often the program is to tick now: quickly while any clock of the engine runs, once for each beat while none does, once in `BEAT_RESTED` after a minute of that, and once for each of
    /// the slower beats of a Thread that sleeps.
    pub(in crate::acp) fn tick_rate(&self) -> Rate {
        if self.counts_time() {
            Rate::Quick
        } else if self.phase == Phase::Asleep {
            Rate::Asleep
        } else if self.rest.is_deep(self.now) {
            Rate::Rested
        } else {
            Rate::Resting
        }
    }

    /// Notes, after an event, whether the engine counts the time: a minute of none is what slows the beat (`Rate::Rested`), and anything that counts, a turn or a wait, begins the minute again.
    pub(super) fn note_rest(&mut self) {
        let counting = self.counts_time();
        self.rest.note(counting, self.now);
    }

    /// How long the program waits between two beats, which tell a window that it is there: a second, and while the Thread sleeps `BEAT_ASLEEP`. A Thread that has rested for a
    /// minute is ticked once in `BEAT_RESTED` (`Rate::Rested`), and every tick it gets is a beat, so it needs no number of its own here.
    pub(super) fn beat_every(&self) -> Duration {
        if self.phase == Phase::Asleep { BEAT_ASLEEP } else { BEAT }
    }

    /// Whether the engine counts the time: every wait that `tick` and the looks that it makes end by the clock. A new wait that a tick ends is named
    /// here, or it ends a beat late (a tick of an engine that counts nothing tells nothing but the beat, and every test that ticks one holds it to that).
    fn counts_time(&self) -> bool {
        !matches!(self.phase, Phase::Idle | Phase::Asleep)
            || self.retry_at.is_some()
            || self.again.waiting.is_some()
            || self.self_compacting.is_some()
            || self.work.counts_time()
            || self.changes.values().any(|change| !change.taken_back)
            || !self.change_holds.is_empty()
            || self.scope_counts_time()
            || self.model_wait.is_some()
            || self.command_end.counts_time()
            || !self.tool_asks.is_empty()
            || !self.kept_asks.is_empty()
            || self.terminals.counts_time()
            || !self.pending_steers.is_empty()
            || self.keeping.counts_time()
            || self.cancelling.is_some()
            || !self.helper_stops.is_empty()
            || self.spinner
            || self.restarting.is_some()
            || self.late_state.is_some()
    }
}

/// Tells the threads that follow the engine's rate (the one that ticks, the one that looks at the commands) when it changes and not before.
pub(in crate::acp) struct Pacer {
    told: Rate,
    to: Vec<Sender<Rate>>,
}

impl Pacer {
    /// The threads begin at the quick rate: the engine is starting.
    pub(in crate::acp) fn new(to: Vec<Sender<Rate>>) -> Pacer {
        Pacer { told: Rate::Quick, to }
    }

    /// Looks at the engine, and says the rate if it is not the one that was said last.
    pub(in crate::acp) fn follow(&mut self, engine: &Engine) {
        let rate = engine.tick_rate();
        if rate != self.told {
            self.told = rate;
            for to in &self.to {
                let _ = to.send(rate);
            }
        }
    }
}

/// Runs `look` every `every` while the engine counts time and once more when it stops counting (what is left under the agent then is what the look has to
/// keep), and not at all while the Thread waits for its person: a command starts only because the agent was asked something. Ends when nobody hears it.
/// Only a Unix looks at the commands (a group of its own to end), so a Windows build has none of it.
#[cfg(unix)]
pub(in crate::acp) fn keep_looking(rates: &Receiver<Rate>, every: Duration, look: impl Fn()) {
    let mut rate = Rate::Quick;
    loop {
        let heard = match rate {
            Rate::Quick => rates.recv_timeout(every),
            Rate::Resting | Rate::Asleep | Rate::Rested => rates.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match heard {
            Ok(told) => {
                if told != Rate::Quick && rate == Rate::Quick {
                    look();
                }
                rate = told;
            }
            Err(RecvTimeoutError::Timeout) => look(),
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Sends a tick every `Rate::every` of the rate that it was last told, and the width of the terminal when it is not the one it was: a change of rate is
/// looked at at once, so that what is drawn first after a rest is drawn at the width that the terminal has. Ends when nobody hears it.
pub(in crate::acp) fn keep_ticking(to: &Sender<Ev>, rates: &Receiver<Rate>, interactive: bool, columns: impl Fn() -> usize) {
    let mut width = columns();
    let mut rate = Rate::Quick;
    loop {
        match rates.recv_timeout(rate.every(interactive)) {
            Ok(told) => rate = told,
            Err(RecvTimeoutError::Timeout) => {
                if to.send(Ev::Tick).is_err() {
                    return;
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let now = columns();
        if now != width {
            width = now;
            if to.send(Ev::Resize(width)).is_err() {
                return;
            }
        }
    }
}
