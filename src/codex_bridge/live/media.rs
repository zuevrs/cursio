//! Scheduling for the dedicated subscription host. Remote audio goes through
//! WebRTC's echo reference. The system reader is outside that reference.
use std::sync::{atomic::{AtomicBool, Ordering}, mpsc::{Receiver, RecvTimeoutError}};
use std::time::{Duration, Instant};

pub(crate) fn receive<T>(input: &Receiver<T>, until: Instant, stop: &AtomicBool, failure: &'static str)
    -> Result<T, &'static str>
{
    loop {
        if stop.load(Ordering::Acquire) { return Err("Cancelled") }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() { return Err(failure) }
        let wait = left.min(Duration::from_millis(50));
        match input.recv_timeout(wait) {
            Ok(value) => return Ok(value),
            Err(RecvTimeoutError::Disconnected) => return Err(failure),
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

#[derive(Default)]
pub(crate) struct Playback {
    quiet_since: Option<Instant>,
    talking: bool,
    onset: Option<Instant>,
}

impl Playback {
    // Don't infer silence during a stalled inspection. Require consecutive
    // quiet samples before granting the local reader access to the speaker.
    pub(crate) fn sample(&mut self, now: Instant, speaker: u64, mic: u64, reading: bool) -> bool {
        if speaker > 80 {
            self.talking = true;
            self.quiet_since = None;
        } else if now.duration_since(*self.quiet_since.get_or_insert(now)) >= Duration::from_millis(400) {
            self.talking = false;
        }
        // Only interrupt the local reader. Codex handles remote barge-in
        // itself. Never route a peak as a transcript or a command.
        if !reading || mic <= 80 {
            self.onset = None;
            return false;
        }
        now.duration_since(*self.onset.get_or_insert(now)) >= Duration::from_millis(70)
    }

    pub(crate) fn grant(&self, requested: bool) -> bool {
        requested && !self.talking
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delayed_audio_and_interruption() {
        let mut p = Playback::default();
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        p.sample(start, 500, 0, false);
        p.sample(at(800), 0, 0, false);
        assert!(!p.grant(true));
        p.sample(at(1040), 400, 0, false);
        p.sample(at(1120), 0, 0, false);
        p.sample(at(1520), 0, 0, false);
        assert!(p.grant(true));
        assert!(!p.sample(at(1600), 0, 300, true));
        assert!(!p.sample(at(1680), 0, 0, true));
        assert!(!p.sample(at(1760), 0, 300, true));
        assert!(p.sample(at(1840), 0, 400, true));
        assert!(!p.grant(false));
        assert!(!p.sample(at(1920), 0, 400, false));
    }

    #[test]
    fn cancelled_connection_ignores_late_reply() {
        let (tx, rx) = std::sync::mpsc::channel();
        let stop = AtomicBool::new(false);
        let end = Instant::now() + crate::testkit::slack_for(Duration::from_secs(2));
        tx.send(1).unwrap();
        assert_eq!(receive(&rx, end, &stop, "closed"), Ok(1));
        stop.store(true, Ordering::Release);
        tx.send(2).unwrap();
        assert!(receive(&rx, end, &stop, "closed").is_err());
        drop(tx);
        stop.store(false, Ordering::Release);
        assert_eq!(receive(&rx, end, &stop, "closed"), Ok(2));
        assert!(receive(&rx, end, &stop, "closed").is_err());
    }
}
