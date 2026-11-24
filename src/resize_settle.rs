//! When a pane tells its program how big it has become (`terminal.smooth_resize`, b3500).
//!
//! A pane lays its own copy of the screen out again at every frame in which its space changed, and that is not what this decides: the text moves with the edge that is dragged either
//! way. What it decides is when the program is told (`Request::Resize`, which the program answers by drawing itself again). A drag of a divider or of the window's edge changes the size at
//! almost every frame, and a program that is told each of them draws itself again each time, over a copy that has moved on by the time its drawing comes back. With the setting on the
//! program is told the size that stood still for `QUIET`, once, and the copy that the window shows has been following the edge all the while.
//!
//! The decision is arithmetic of a size, the size the program has, a switch and a time, so that it is pinned by tests that need no window: the time is a parameter, and a test walks it.

use std::time::{Duration, Instant};

/// How long a size must stand still before the program is told it, with the setting on. The pause after the last frame of a drag is what says that the drag is over; this is a little
/// longer than the frames of a drag are apart, and shorter than a person waits for a program to catch up.
pub const QUIET: Duration = Duration::from_millis(120);

/// A size as the program is told it: columns, rows, and the width and height of a cell in whole points (`Terminal::sent`).
pub type Size = (u16, u16, u16, u16);

/// What a frame that wants a size does about telling the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Say {
    /// Tell it now.
    Now,
    /// Not yet: the size has not stood still for the quiet time. `Settle::due` says how long is left, and a frame is wanted then, because a pane that is not drawn asks for nothing.
    Later,
    /// There is nothing to tell: the program has this size already.
    Nothing,
}

/// What a pane remembers of a size it has not told yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settle {
    /// The size that is waiting to be told, and the time of the first frame that wanted it: a frame that wants another size begins the wait again.
    held: Option<(Size, Instant)>,
}

impl Settle {
    /// A frame at `now` wants the pane to be `wanted`, the program was last told `told` (none: it has never been told one), and the setting is `smooth`.
    ///
    /// With the setting off, and for the very first size (a program that has not been told any is not drawing yet, and waiting would only start it late), the answer is `Now` for any size the
    /// program does not have. With it on, a size that the program does not have is held, and told when a frame finds it has stood for `QUIET`.
    pub fn frame(&mut self, wanted: Size, told: Option<Size>, smooth: bool, now: Instant) -> Say {
        if told == Some(wanted) {
            self.held = None;
            return Say::Nothing;
        }
        if !smooth || told.is_none() {
            self.held = None;
            return Say::Now;
        }
        match self.held {
            Some((held, since)) if held == wanted => {
                if now.saturating_duration_since(since) >= QUIET {
                    self.held = None;
                    Say::Now
                } else {
                    Say::Later
                }
            }
            _ => {
                self.held = Some((wanted, now));
                Say::Later
            }
        }
    }

    /// How long it is, at `now`, until the size that waits is due: none when none waits. A pane that is not drawn asks for no frame, so the frame that tells the program is asked for with this.
    pub fn due(&self, now: Instant) -> Option<Duration> {
        let (_, since) = self.held?;
        Some(QUIET.saturating_sub(now.saturating_duration_since(since)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Size = (100, 30, 8, 16);
    const B: Size = (99, 30, 8, 16);
    const C: Size = (98, 30, 8, 16);

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn with_the_setting_off_every_new_size_is_told_at_once_and_a_size_the_program_has_is_not() {
        let (mut settle, start) = (Settle::default(), Instant::now());
        assert_eq!(settle.frame(B, Some(A), false, start), Say::Now);
        assert_eq!(settle.frame(C, Some(A), false, start + ms(16)), Say::Now, "each frame of a drag is told, as it always was");
        assert_eq!(settle.frame(A, Some(A), false, start + ms(32)), Say::Nothing);
        assert_eq!(settle.due(start + ms(32)), None, "nothing is held while the setting is off");
    }

    #[test]
    fn the_first_size_is_never_held_whatever_the_setting_says() {
        let (mut settle, start) = (Settle::default(), Instant::now());
        assert_eq!(settle.frame(A, None, true, start), Say::Now, "a program that was told no size is not drawing yet");
        assert_eq!(settle.due(start), None);
    }

    #[test]
    fn a_drag_is_told_once_after_its_last_frame_has_stood_for_the_quiet_time() {
        let (mut settle, start) = (Settle::default(), Instant::now());
        let mut told = vec![];
        let mut sent = Some(A);
        // A hundred frames of a drag, one each 16 ms, each at a size of its own.
        for frame in 0..100u64 {
            let wanted: Size = (99 - frame as u16 % 40, 30, 8, 16);
            let now = start + ms(frame * 16);
            if settle.frame(wanted, sent, true, now) == Say::Now {
                told.push(wanted);
                sent = Some(wanted);
            }
        }
        assert!(told.is_empty(), "a drag that changes the size at each frame tells the program nothing: {told:?}");
        // The drag ends: the pane stands at the last size, and the frame that the wake-up asks for finds it has stood.
        let last: Size = (99 - 99 % 40, 30, 8, 16);
        let end = start + ms(99 * 16);
        assert_eq!(settle.frame(last, sent, true, end + ms(60)), Say::Later, "the size has stood for 60 ms");
        assert_eq!(settle.due(end + ms(60)), Some(QUIET - ms(60)), "and 60 ms more are to wait");
        assert_eq!(settle.frame(last, sent, true, end + QUIET), Say::Now, "and now it has stood for the quiet time");
        assert_eq!(settle.due(end + QUIET), None, "told, it is no longer held");
        sent = Some(last);
        assert_eq!(settle.frame(last, sent, true, end + QUIET + ms(16)), Say::Nothing);
    }

    #[test]
    fn a_frame_that_wants_another_size_begins_the_wait_again() {
        let (mut settle, start) = (Settle::default(), Instant::now());
        assert_eq!(settle.frame(B, Some(A), true, start), Say::Later);
        assert_eq!(settle.frame(B, Some(A), true, start + ms(100)), Say::Later);
        assert_eq!(settle.due(start + ms(100)), Some(ms(20)));
        assert_eq!(settle.frame(C, Some(A), true, start + ms(110)), Say::Later);
        assert_eq!(settle.due(start + ms(110)), Some(QUIET), "another size at 110 ms: the 120 ms count from there");
        assert_eq!(settle.frame(C, Some(A), true, start + ms(229)), Say::Later);
        assert_eq!(settle.frame(C, Some(A), true, start + ms(230)), Say::Now);
    }

    #[test]
    fn a_size_that_goes_back_to_what_the_program_has_is_never_told() {
        let (mut settle, start) = (Settle::default(), Instant::now());
        assert_eq!(settle.frame(B, Some(A), true, start), Say::Later);
        assert!(settle.due(start).is_some());
        assert_eq!(settle.frame(A, Some(A), true, start + ms(50)), Say::Nothing, "the drag came back to where it began");
        assert_eq!(settle.due(start + ms(60)), None, "and nothing is held");
    }

    #[test]
    fn the_time_to_the_wake_up_counts_down_from_the_first_frame_of_the_size_and_ends_at_nothing() {
        let (mut settle, start) = (Settle::default(), Instant::now());
        assert_eq!(settle.due(start), None, "nothing waits at rest");
        settle.frame(B, Some(A), true, start);
        assert_eq!(settle.due(start), Some(QUIET));
        assert_eq!(settle.due(start + ms(70)), Some(ms(50)));
        assert_eq!(settle.due(start + ms(500)), Some(Duration::ZERO), "a size that is overdue is due now, not later");
    }

    #[test]
    fn turning_the_setting_off_while_a_size_waits_tells_it_at_the_next_frame() {
        let (mut settle, start) = (Settle::default(), Instant::now());
        assert_eq!(settle.frame(B, Some(A), true, start), Say::Later);
        assert_eq!(settle.frame(B, Some(A), false, start + ms(10)), Say::Now, "the setting went off: the program is told at once");
        assert_eq!(settle.due(start + ms(10)), None);
    }
}
