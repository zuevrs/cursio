//! How often what a program says may cause something outside the terminal: the replies it is given, the moves of the rail and the notices. A
//! program can write as fast as it can, and the spec says a terminal SHOULD rate-limit what a record causes there; so each number has a reason,
//! and each rule is arithmetic on the times it is told (`Instant`s passed in), so that no test sleeps and none depends on the clock it ran at.

use std::time::{Duration, Instant};

/// The replies to the probe that a pane gives in a second, once its first few are spent. A program asks once when it starts (Claude Code asks
/// one time) and one that tries again needs a handful; the reply is a fixed line of under a hundred bytes that is written into the program's
/// own input, so a program that asks in a loop would fill its own input, and its shell's, with replies: four a second is more than any honest
/// program asks, and a loop at the speed of the pty gets no more than that.
pub const REPLIES_PER_SECOND: u32 = 4;
/// How many replies may be given at once to a program that has not asked for a while (the first ones, before the rate holds).
pub const REPLIES_AT_ONCE: u32 = 4;

/// The rail is moved by a program's reports no oftener than this: ten times a second. The hooks of an agent are one process each, which starts,
/// reads its file and talks to the server, and a stream of them has never moved a rail faster; a program that writes fifty reports a second
/// moves it ten times, and the word that came last is the one it ends on.
pub const RAIL_EVERY: Duration = Duration::from_millis(100);

/// A word that wants a look (`blocked`, `done`, `error`) is told no oftener than this for one pane, which is the notice that follows it and the
/// mark on its tab. The system's banner has a gap of one second of its own (`notify::Notifier`); two seconds is what the spec's rule is asked
/// to be here, so a program that flips between `blocked` and `working` many times a second makes one notice every two seconds, and the last of
/// its words is still the one the rail ends on, told when the gap is over.
pub const NOTICE_EVERY: Duration = Duration::from_secs(2);

/// The replies to the probe that one pane has given, as a bucket: `REPLIES_AT_ONCE` of them are there when it is full and one comes back every
/// `1 / REPLIES_PER_SECOND` of a second.
#[derive(Clone, Copy, Debug)]
pub struct Asked {
    tokens: f64,
    at: Option<Instant>,
}

impl Default for Asked {
    fn default() -> Asked {
        Asked { tokens: f64::from(REPLIES_AT_ONCE), at: None }
    }
}

impl Asked {
    /// Whether the probe asked at `now` is answered. A probe that is not is not answered later either: the program asks again if it needs to.
    pub fn allow(&mut self, now: Instant) -> bool {
        match self.at {
            Some(before) => {
                let passed = now.saturating_duration_since(before).as_secs_f64();
                self.tokens = (self.tokens + passed * f64::from(REPLIES_PER_SECOND)).min(f64::from(REPLIES_AT_ONCE));
                // Time only goes on: a time that is earlier than the last one is no time passed, and does not give the time back.
                self.at = Some(before.max(now));
            }
            None => self.at = Some(now),
        }
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            true
        } else {
            false
        }
    }
}

/// When a gap since the last time has passed.
#[derive(Clone, Copy, Debug, Default)]
pub struct Gap {
    last: Option<Instant>,
}

impl Gap {
    pub fn is_over(&self, now: Instant, gap: Duration) -> bool {
        self.last.is_none_or(|last| now.saturating_duration_since(last) >= gap)
    }

    pub fn mark(&mut self, now: Instant) {
        self.last = Some(now);
    }
}

/// The three gaps of one pane's reports: the moves of the rail and the words that want a look.
#[derive(Clone, Copy, Debug, Default)]
pub struct Paces {
    pub rail: Gap,
    pub notice: Gap,
}

impl Paces {
    /// Whether a word may be told at `now`: the rail's gap, and for a word that wants a look the notice's as well. Nothing is marked.
    pub fn allow(&self, now: Instant, wants_a_look: bool) -> bool {
        self.rail.is_over(now, RAIL_EVERY) && (!wants_a_look || self.notice.is_over(now, NOTICE_EVERY))
    }

    /// A word was told at `now`.
    pub fn told(&mut self, now: Instant, wants_a_look: bool) {
        self.rail.mark(now);
        if wants_a_look {
            self.notice.mark(now);
        }
    }
}
