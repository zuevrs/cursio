//! Microphone capture and ownership across changes to the local voice target.
use super::CaptureId;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const RATE: usize = 24_000;
const MAX: usize = RATE * 60;

#[derive(Default)]
struct Samples {
    phase: f64,
    rate: f64,
    sum: f64,
    data: Vec<i16>,
    invalid: bool,
}

#[derive(Clone, Default)]
pub(crate) struct Tap(Arc<Mutex<Samples>>);

impl Tap {
    // Area averaging across callback boundaries, including 44.1 kHz microphones.
    pub(crate) fn push(&self, rate: f64, samples: &[f32]) {
        let Ok(mut s) = self.0.try_lock() else { return };
        if s.invalid || rate.fract() != 0.0 || !(8000.0..=192000.0).contains(&rate) {
            s.invalid = true;
            return;
        }
        if s.rate != 0. && s.rate != rate { s.invalid = true; return }
        s.rate = rate;
        for &sample in samples {
            if !sample.is_finite() { s.invalid = true; return }
            let mut left = RATE as f64;
            while left > 0.0 {
                let part = left.min(rate - s.phase);
                s.sum += sample.clamp(-1., 1.) as f64 * part;
                s.phase += part;
                left -= part;
                if s.phase >= rate {
                    if s.data.len() == MAX { s.invalid = true; return }
                    let value = (s.sum * 32767.0 / rate).round() as i16;
                    s.data.push(value);
                    s.phase = 0.;
                    s.sum = 0.;
                }
            }
        }
    }

    // A watch hears the output too. Only carry the onset that interrupted it.
    pub(super) fn adopt(&self, preroll: Duration) {
        if let Ok(mut s) = self.0.lock() {
            let keep = (preroll.as_secs_f64().min(2.) * RATE as f64) as usize;
            let discard = s.data.len().saturating_sub(keep);
            s.data.drain(..discard);
            if keep == 0 {
                s.phase = 0.;
                s.sum = 0.;
            }
        }
    }

    pub(super) fn discard(self) {
        if let Ok(mut s) = self.0.lock() {
            s.invalid = true;
            s.data.clear();
        }
    }

    #[cfg(test)]
    fn finish(self) -> Option<Vec<i16>> {
        let mut s = self.0.lock().ok()?;
        if s.invalid { return None }
        s.invalid = true;
        Some(std::mem::take(&mut s.data))
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Endpoint {
    port: u16,
    model: String,
    voice: String,
}

impl Endpoint {
    pub(super) fn new(port: u16, model: &str, voice: &str) -> Option<Self> {
        let name = |s: &str| !s.is_empty() && s != "." && s != ".."
            && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b));
        (port != 0 && model.len() <= 128 && model.split('/').all(name)
            && (voice.is_empty() || voice.len() <= 128 && name(voice)))
            .then(|| Self { port, model: model.into(), voice: voice.into() })
    }
}

#[derive(Default)]
pub(super) struct Lane {
    pub endpoint: Option<Endpoint>,
    pub selected: bool,
    pub capture: Option<(CaptureId, Tap)>,
    pub watch: Option<(CaptureId, Tap)>,
    pub unverified: Option<CaptureId>,
}

impl Lane {
    pub(super) fn configure(&mut self, port: u16, model: &str, voice: &str) -> bool {
        let endpoint = Endpoint::new(port, model, voice);
        // Keep the explicit selection even for invalid IDs: a rejected voice
        // question must not silently change its destination to the Thread.
        let selected = port != 0 && !model.is_empty();
        if self.selected == selected && self.endpoint == endpoint { return false }
        self.selected = selected;
        self.endpoint = endpoint;
        self.revoke();
        true
    }

    pub(super) fn revoke(&mut self) {
        for (_, tap) in [self.capture.take(), self.watch.take()].into_iter().flatten() {
            tap.discard();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mono_pcm_has_the_same_duration_on_both_builtin_rates() {
        for rate in [44100, 48000] {
            let tap = Tap::default();
            for block in vec![0.25; rate].chunks(512) { tap.push(rate as f64, block); }
            let data = tap.finish().unwrap();
            assert_eq!(data.len(), RATE);
            assert!(data.iter().all(|n| *n == 8192));
        }
    }

    #[test]
    fn adopted_audio_leaves_the_preceding_speech_behind() {
        let tap = Tap::default();
        tap.push(24000., &vec![0.5; RATE]);
        tap.push(24000., &vec![-0.5; RATE / 2]);
        tap.adopt(Duration::from_millis(500));
        let data = tap.finish().unwrap();
        assert_eq!(data.len(), RATE / 2);
        assert!(data.iter().all(|n| *n < 0));
    }

    #[test]
    fn zero_preroll_cannot_mix_a_fraction_of_the_watch_into_the_question() {
        let tap = Tap::default();
        tap.push(48000., &[1.]);
        tap.adopt(Duration::ZERO);
        tap.push(48000., &[-0.5, -0.5]);
        assert_eq!(tap.finish().unwrap(), [-16384]);
        let bad = Tap::default();
        bad.push(44100., &[0.2, f32::NAN, 0.25]);
        assert!(bad.finish().is_none());
    }

    #[test]
    fn disabled_by_default_and_rejects_addresses_or_query_parameters() {
        assert!(Endpoint::new(3045, "group/local", "alt").is_some());
        assert!(Endpoint::new(3045, "../outside", "alt").is_none());
        assert!(Endpoint::new(0, "test", "one").is_none());
        assert!(Endpoint::new(5000, "foo&key=bar", "").is_none());
        assert!(Endpoint::new(5000, "test", "https://example.org").is_none());
        assert!(Endpoint::new(5000, "test", "").is_some());
    }

    #[test]
    fn changing_the_local_target_revokes_only_its_own_microphone() {
        let mut a = Lane::default();
        let mut b = Lane::default();
        assert!(!a.selected);
        assert!(a.configure(6100, "small", "alto"));
        assert!(!a.configure(6100, "small", "alto"));
        let capture = Tap::default();
        capture.push(44100., &[0.2; 300]);
        let other = Tap::default();
        other.push(48000., &[0.8; 200]);
        // Keep the callback handles alive across an endpoint change.
        let callback = capture.clone();
        let second = other.clone();
        let id = CaptureId::new(super::super::Call::next(), 1);
        a.capture = Some((id, capture));
        b.capture = Some((CaptureId::new(super::super::Call::next(), 1), other));
        assert!(a.configure(6100, "small", "bass"));
        callback.push(44100., &[0.4; 160]);
        assert!(callback.finish().is_none());
        assert_eq!(second.finish().unwrap().len(), 100);
        assert!(a.configure(6100, "invalid?query", ""));
        assert!(a.selected && a.endpoint.is_none());
        assert!(a.configure(0, "", ""));
        assert!(!a.selected);
    }
}
