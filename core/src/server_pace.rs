//! How often `watch_panes` looks at the program in front of each pane. The look is the dear part of its visit: on a Unix it reads the foreground group of the
//! pane, the name of the program and its folder from the system, and on Windows it lists every program that runs (`procinfo::Listed`): once for a tick that looks, whatever
//! the number of panes, and not at all on a tick that does not (it was once for each pane, twice, at every tick, whatever the panes did).
//!
//! While any pane is not quiet the watch looks at every pane at every tick, as it always did. While every pane is quiet it looks at one tick in `QUIET_TICKS`
//! and takes what that look found for the ticks between (`Fronts`), so a program that starts in a quiet pane is seen up to `QUIET_TICKS` ticks later: twenty-one
//! seconds. A program that starts says so on the pane's screen nearly always (a line that a person types is echoed), and that ends the quiet: the next tick looks
//! at once. What the visit does with what is in front (the stamps of the shell, the password, the ports, a helper that is gone) goes on at every tick, with what
//! the last look found. The veto of a Thread that is asked to sleep (`runs_for`, which reads the process list) is not touched.

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// The time between two ticks of the watch of the panes, in milliseconds.
pub(super) const TICK_MS: u64 = 700;

/// How many ticks of the watch go by between two looks at the programs in front while every pane is quiet: one tick in thirty looks and the other twenty-nine do not,
/// so at `TICK_MS` a tick a program that was started in a quiet pane is seen up to twenty-one seconds later.
pub(super) const QUIET_TICKS: u32 = 30;

/// How long a pane must have printed nothing to be quiet. A program that starts in a pane is seen while the line that started it is still on the screen, with ticks
/// to spare (`TICK_MS`), and the pane is not quiet again until the program has been silent for this long.
pub(super) const QUIET_FOR: Duration = Duration::from_secs(10);

/// What the watch reads of a pane, under the lock that it takes anyway, to tell whether the pane is quiet.
#[derive(Clone, Copy, Debug)]
pub(super) struct Sign {
    /// How long the program has printed nothing (`PaneInner::silence`, the one measure of silence that the server has).
    pub(super) silence: Duration,
    /// The pane is a Thread: its program beats on its screen (a second apart, five while the Thread sleeps), and a beat is no sign of a program that starts.
    pub(super) is_thread: bool,
    /// The pane's agent is at work or waits for its person, by its own last word: what is in front of it is looked at as it always was, for the end of its program is told.
    pub(super) at_work: bool,
}

impl Sign {
    /// What the watch reads of a pane. `chat` is whether the pane was started to run a Thread and `chat_over` whether that Thread has said it is over: a Thread that is over
    /// beats no more and its program is on its way out, so it is a pane like any other, and the prompt of the shell that comes back after the program is a print that
    /// ends the quiet (otherwise the program that ended is still named in front for up to twenty-one seconds, and the band's `Resume Thread` is refused as "something else
    /// is running in this pane").
    pub(super) fn of(silence: Duration, chat: bool, chat_over: bool, at_work: bool) -> Sign {
        Sign { silence, is_thread: chat && !chat_over, at_work }
    }

    /// Whether the pane is quiet: it prints nothing (a Thread says only that it beats) and its agent is not at work.
    pub(super) fn is_quiet(self) -> bool {
        !self.at_work && (self.is_thread || self.silence >= QUIET_FOR)
    }
}

/// What the watch keeps of its looks at the programs in front of the panes, and when it looks again.
pub(super) struct Fronts<T> {
    /// The ticks that every pane was quiet for since the last look.
    quiet_ticks: u32,
    /// Whether this tick looks at every pane.
    looks: bool,
    /// What the last look found in each pane that was looked at.
    kept: HashMap<u32, T>,
}

impl<T: Clone> Fronts<T> {
    /// A watch that has looked at nothing: the first tick looks at every pane.
    pub(super) fn new() -> Fronts<T> {
        Fronts { quiet_ticks: 0, looks: true, kept: HashMap::new() }
    }

    /// Begins a tick of the watch. `quiet` is whether every pane that has not ended is quiet; `live` says which panes the server still has, and what is kept of the others is let go of.
    pub(super) fn tick(&mut self, quiet: bool, live: impl Fn(u32) -> bool) {
        self.kept.retain(|id, _| live(*id));
        if quiet {
            self.quiet_ticks += 1;
        } else {
            self.quiet_ticks = QUIET_TICKS;
        }
        self.looks = self.quiet_ticks >= QUIET_TICKS;
        if self.looks {
            self.quiet_ticks = 0;
        }
    }

    /// What is in front of pane `id` at this tick: what `look` finds when the tick looks, and what the last look found when it does not. A pane that was never looked
    /// at is looked at now, and a look that finds nothing (the pane has ended) keeps nothing.
    pub(super) fn of(&mut self, id: u32, look: impl FnOnce() -> Option<T>) -> Option<T> {
        let kept = self.kept.get(&id).filter(|_| !self.looks);
        if let Some(kept) = kept {
            return Some(kept.clone());
        }
        let found = look();
        match &found {
            Some(found) => {
                self.kept.insert(id, found.clone());
            }
            None => {
                self.kept.remove(&id);
            }
        }
        found
    }
}

/// How seldom the housekeeping of the standing server is handed a round (the saving of the scrollback, the tapes, the look at whether the server has anything left to keep): once in this time, at a tick of the watch.
/// It has no timer of its own; the watch of the panes ticks every `TICK_MS` anyway, and a round on every second tick is what a second asks for at a tick of 0.7 s.
pub(super) const ROUND_EVERY: Duration = Duration::from_secs(1);

/// When the watch hands the housekeeping a round: the first tick does, and then each tick that comes `ROUND_EVERY` or more after the last round.
pub(super) struct Rounds {
    last: Option<Instant>,
}

impl Rounds {
    pub(super) fn new() -> Rounds {
        Rounds { last: None }
    }

    /// Whether a round is due at this tick, made at `now`; a round that is due is counted as handed over.
    pub(super) fn due(&mut self, now: Instant) -> bool {
        let due = self.last.is_none_or(|last| now.saturating_duration_since(last) >= ROUND_EVERY);
        if due {
            self.last = Some(now);
        }
        due
    }
}

/// How long a round of the housekeeping may take for the next one to be made by the watch of the panes itself, on the tick that it is awake for, and not handed to the housekeeping thread. A round at rest looks at the
/// panes and finds nothing to write, which takes a fraction of a millisecond even with hundreds of panes, and a thread that is woken for that is one more wake of the process for each round (0.7 a second at the tick of `TICK_MS`).
pub(super) const SHORT_ROUND: Duration = Duration::from_millis(5);

/// Who makes the round that is due.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Who {
    /// The watch of the panes, on its own tick.
    Watch,
    /// The housekeeping thread, woken for it: the one that waits on the disk.
    Thread,
}

/// Who makes the round that is due, by how long the last one took (none before the first). The first round tidies what the start of the server left, and a round that took longer than `SHORT_ROUND` had something to
/// write: the next is the thread's, so that the watch is not held up by a disk twice in a row, and it is the watch's again as soon as a round was short.
pub(super) fn who_takes(last: Option<Duration>) -> Who {
    match last {
        Some(took) if took <= SHORT_ROUND => Who::Watch,
        _ => Who::Thread,
    }
}
