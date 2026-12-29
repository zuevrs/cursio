//! A short history of microphone peaks for the existing call strip. Nothing
//! from the speaker, the transcript or the audio samples enters the meter.
use std::time::{Duration, Instant};

const PERIOD: Duration = Duration::from_millis(80);
const BARS: usize = 10;
const BITS: usize = 6;
const MAX: u64 = (1 << BITS) - 1;
const HISTORY: u64 = (1 << (BARS * BITS)) - 1;

#[derive(Default)]
pub(super) struct Meter {
    start: Option<Instant>,
    peak: u64,
    levels: u64,
}

impl Meter {
    pub(super) fn observe(&mut self, now: Instant, input: u64, muted: bool) -> u64 {
        if muted {
            *self = Self::default();
            return 0;
        }
        let elapsed = now.saturating_duration_since(*self.start.get_or_insert(now));
        if elapsed >= PERIOD {
            let count = (elapsed.as_millis() / PERIOD.as_millis()).min(BARS as u128) as usize;
            // Do not fill a stall with the last known peak.
            self.levels = (self.levels << (BITS * count)) & HISTORY;
            self.start = Some(now);
            self.peak = 0;
        }
        self.peak = self.peak.max(input);
        // Keep quiet speech visible without treating it as a voice command.
        let level = ((self.peak as f32 / 4096.0).sqrt().min(1.0) * MAX as f32).round() as u64;
        self.levels = (self.levels & !MAX) | level;
        self.levels
    }
}

pub(super) fn levels(history: u64) -> Vec<f32> {
    (0..BARS).rev().map(|n| ((history >> (BITS * n)) & MAX) as f32 / MAX as f32).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quiet_input_is_not_silence_and_a_muted_sample_cannot_return() {
        let start = Instant::now();
        let mut meter = Meter::default();
        assert_eq!(meter.observe(start, 0, false), 0);
        let quiet = meter.observe(start, 36, false);
        assert!(quiet > 0);
        assert_eq!(meter.observe(start, 0, false), quiet);
        let samples = levels(meter.observe(start + PERIOD, u64::MAX, false));
        assert!(samples.last().unwrap() > levels(quiet).last().unwrap());
        assert_eq!(meter.observe(start + PERIOD, u64::MAX, true), 0);
        assert_eq!(meter.observe(start + PERIOD * 2, 0, false), 0);
    }

    #[test]
    fn a_stalled_transport_never_repeats_a_peak() {
        let start = Instant::now();
        let mut meter = Meter::default();
        meter.observe(start, 400, false);
        let history = levels(meter.observe(start + PERIOD * 3, 0, false));
        assert_eq!(history.iter().filter(|v| **v > 0.0).count(), 1);
        assert_eq!(meter.observe(start + Duration::from_secs(8), 0, false), 0);
    }
}
