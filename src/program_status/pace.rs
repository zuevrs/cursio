//! How often what a program says may cause something outside the terminal. A program can write as fast as it can, and the spec says a terminal
//! SHOULD rate-limit what a record causes there; so each number has a reason, and each rule is arithmetic on the times it is told (`Instant`s
//! passed in), so that no test sleeps and none depends on the clock it ran at. This is the reply to the probe; the rail's and the notices' come after.

use std::time::Instant;

/// The replies to the probe that a pane gives in a second, once its first few are spent. A program asks once when it starts (Claude Code asks
/// one time) and one that tries again needs a handful; the reply is a fixed line of under a hundred bytes that is written into the program's
/// own input, so a program that asks in a loop would fill its own input, and its shell's, with replies: four a second is more than any honest
/// program asks, and a loop at the speed of the pty gets no more than that.
pub const REPLIES_PER_SECOND: u32 = 4;
/// How many replies may be given at once to a program that has not asked for a while (the first ones, before the rate holds).
pub const REPLIES_AT_ONCE: u32 = 4;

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
