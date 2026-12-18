//! Whether this computer slept while a loop was waiting, read from two clocks: the wall clock goes on while a computer sleeps, and the steady one
//! (`Instant`) stops. A connection that was up before a sleep is in doubt after it, so each connection that is not the session's own asks this for
//! itself (the file connection in `far`, the forwards in `forward`); the heartbeat of the session reads the same two clocks in its own loop
//! (`session::watch`, which is of the window's build only, and these two are of every build).

use std::time::{Duration, Instant, SystemTime};

/// A stretch of time that passed on the wall clock and not on the steady one, longer than this, means that the computer slept (or was held still by
/// something else: either way a connection that was up is in doubt).
pub const SLEPT: Duration = Duration::from_secs(5);

/// Whether the computer slept, from how long a stretch was on the wall clock and how long on the steady one.
pub fn slept(wall: Duration, steady: Duration) -> bool {
    wall.saturating_sub(steady) > SLEPT
}

/// The two clocks as they were at the last look, kept by a loop from one turn to the next.
pub struct Watch {
    wall: SystemTime,
    steady: Instant,
}

impl Watch {
    pub fn new() -> Watch {
        Watch::at(SystemTime::now(), Instant::now())
    }

    pub fn at(wall: SystemTime, steady: Instant) -> Watch {
        Watch { wall, steady }
    }

    /// Whether the computer slept since the last look, which this is.
    pub fn woke(&mut self) -> bool {
        self.woke_at(SystemTime::now(), Instant::now())
    }

    /// The same, for the two clocks as they read now. A wall clock that went back reads as no time at all.
    pub fn woke_at(&mut self, wall: SystemTime, steady: Instant) -> bool {
        let woke = slept(wall.duration_since(self.wall).unwrap_or_default(), steady.saturating_duration_since(self.steady));
        (self.wall, self.steady) = (wall, steady);
        woke
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stretch_that_only_the_wall_clock_counted_is_a_sleep() {
        let second = Duration::from_secs(1);
        assert!(!slept(second, second));
        assert!(!slept(second * 2, second));
        assert!(!slept(Duration::ZERO, second));
        assert!(slept(Duration::from_secs(3600), second));
        assert!(slept(second * 7, second));
    }

    #[test]
    fn a_watch_says_so_once_for_each_sleep_and_not_again_at_the_next_look() {
        let (wall, steady) = (SystemTime::now(), Instant::now());
        let mut watch = Watch::at(wall, steady);
        let tick = Duration::from_millis(500);
        assert!(!watch.woke_at(wall + tick, steady + tick), "a quiet half second is no sleep");
        // The lid was shut for ten minutes: the wall clock counted them and the steady one did not.
        let slept_for = Duration::from_secs(600);
        assert!(watch.woke_at(wall + tick + slept_for + tick, steady + tick * 2));
        assert!(!watch.woke_at(wall + tick * 3 + slept_for, steady + tick * 3), "it was said, and is not said again");
    }

    #[test]
    fn a_wall_clock_that_was_set_back_is_not_a_sleep() {
        let (wall, steady) = (SystemTime::now(), Instant::now());
        let mut watch = Watch::at(wall, steady);
        let back = wall - Duration::from_secs(3600);
        assert!(!watch.woke_at(back, steady + Duration::from_secs(1)));
    }
}
