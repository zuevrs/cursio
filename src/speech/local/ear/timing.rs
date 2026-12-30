//! All positions are in the same capture's 16 kHz stream. A slow answer can
//! acknowledge only the audio submitted with it, never a later continuation.
use super::{Duration, Mutex, PoisonError};
use super::super::audio::RATE;

#[derive(Default)]
pub struct SampleClock {
    data: Mutex<Position>,
}

#[derive(Default)]
struct Position {
    through: u64,
    voiced: u64,
    speaking: bool,
    submitted: u64,
    decoded: u64,
    partial: String,
}

impl SampleClock {
    #[cfg(test)]
    pub(crate) fn speech_then_silence(&self, words: &str, ms: u64) {
        let voiced = u64::from(RATE);
        self.record((voiced + ms * voiced / 1000, voiced, false), Some(voiced));
        self.decoded(voiced, Some(words));
    }

    pub(super) fn record(&self, position: (u64, u64, bool), submitted: Option<u64>) {
        let mut data = self.data.lock().unwrap_or_else(PoisonError::into_inner);
        (data.through, data.voiced, data.speaking) = position;
        if let Some(end) = submitted { data.submitted = end; }
    }

    pub(super) fn decoded(&self, through: u64, partial: Option<&str>) {
        let mut data = self.data.lock().unwrap_or_else(PoisonError::into_inner);
        data.decoded = through;
        if let Some(words) = partial { words.clone_into(&mut data.partial); }
    }

    /// Echo filtering changes what the window sees. Only revise the same
    /// hypothesis, never a later decode already waiting on the channel.
    pub(crate) fn revise(&self, before: &str, after: &str) {
        let mut data = self.data.lock().unwrap_or_else(PoisonError::into_inner);
        if data.partial == before { after.clone_into(&mut data.partial); }
    }

    /// The window can still be one poll behind the decoder. Never count the
    /// silence following newer words against an older partial on screen.
    pub(crate) fn quiet(&self, words: &str) -> Option<Duration> {
        let data = self.data.lock().unwrap_or_else(PoisonError::into_inner);
        if data.speaking || data.submitted > data.decoded || data.partial != words { return None }
        Some(Duration::from_secs_f64((data.through - data.voiced) as f64 / f64::from(RATE)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speech::local::{audio::{Cut, Segmenter}, fake_tests::{tone, quiet}};

    #[test]
    fn echo_removal_cannot_acknowledge_a_newer_decode() {
        let clock = SampleClock::default();
        clock.record((24000, 12800, false), Some(16000));
        clock.decoded(16000, Some("Готово. Stop"));
        clock.revise("Готово. Stop", "Stop");
        assert_eq!(clock.quiet("Stop"), Some(Duration::from_millis(700)));
        clock.record((36000, 28800, false), Some(32000));
        clock.decoded(32000, Some("Stop the build"));
        clock.revise("Готово. Stop", "Stop");
        assert_eq!(clock.quiet("Stop"), None);
    }

    #[test]
    fn slow_corrections_and_late_decodes_share_the_capture_clock() {
        for (first, correction) in [("Открой окно", "Открой окно настроек"), ("Open the window", "Open the window settings")] {
            for pause in [700, 1400] {
                let mut cut = Segmenter::new(Cut::default());
                let clock = SampleClock::default();
                let start = cut.push_timed(&[tone(500, 3000.), quiet(2500)].concat());
                assert_eq!(start.len(), 1);
                clock.record(cut.position(), Some(start[0].0));
                assert!(cut.push_timed(&[tone(500, 3000.), quiet(pause)].concat()).is_empty());
                clock.record(cut.position(), None);
                clock.decoded(start[0].0, Some(first));
                assert_eq!(clock.quiet(first), None);
                let next = cut.push_timed(&[tone(400, 3000.), quiet(2500)].concat());
                assert_eq!(next.len(), 1);
                clock.record(cut.position(), Some(next[0].0));
                assert_eq!(clock.quiet(first), None);
                clock.decoded(next[0].0, Some(correction));
                assert_eq!(clock.quiet(first), None);
                assert_eq!(clock.quiet(correction), Some(Duration::from_millis(2500)));
            }
        }
    }
}
