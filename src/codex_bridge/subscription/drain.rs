//! An append acknowledgement says nothing about the output device.
//! Require new speaker activity followed by continuous observed silence.
use super::{Duration, Instant, SECOND};

#[derive(Default)]
pub(super) struct Drain {
    awaiting: Option<Instant>,
    playing: bool,
    quiet: Option<Instant>,
    inspected: Option<Instant>,
}

impl Drain {
    pub(super) fn appended(&mut self, now: Instant) {
        self.awaiting = Some(now);
        self.quiet = None;
    }

    pub(super) fn sample(&mut self, now: Instant, peak: u64) {
        if self.inspected.replace(now).is_some_and(|last| now.duration_since(last) > Duration::from_millis(300)) {
            self.quiet = None;
        }
        if peak > 80 {
            self.playing = true;
            self.awaiting = None;
            self.quiet = None;
        } else if self.playing && now.duration_since(*self.quiet.get_or_insert(now)) >= SECOND * 2 {
            self.playing = false;
        }
    }

    pub(super) fn pending(&self, now: Instant) -> bool {
        self.playing || self.awaiting.is_some_and(|at| now.duration_since(at) < SECOND * 8)
    }
}
