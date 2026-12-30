//! Scheduling for the dedicated subscription host. Remote audio goes through
//! WebRTC's echo reference. Only explicit controls change capture.
use std::sync::{atomic::{AtomicBool, Ordering}, mpsc::{Receiver, RecvTimeoutError}};
use std::time::{Duration, Instant};

pub fn receive<T>(input: &Receiver<T>, until: Instant, stop: &AtomicBool, failure: &'static str)
    -> Result<T, &'static str>
{
    receive_while(input, until, || stop.load(Ordering::Acquire), failure)
}

pub fn receive_while<T>(input: &Receiver<T>, until: Instant, cancelled: impl Fn() -> bool, failure: &'static str)
    -> Result<T, &'static str>
{
    loop {
        if cancelled() { return Err("Cancelled") }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() { return Err(failure) }
        let wait = left.min(Duration::from_millis(50));
        match input.recv_timeout(wait) {
            Ok(value) => {
                if cancelled() { return Err("Cancelled") }
                if Instant::now() >= until { return Err(failure) }
                return Ok(value)
            }
            Err(RecvTimeoutError::Disconnected) => return Err(failure),
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

// The host acknowledges controls before it plays anything. Only an
// inspectAudio peak demonstrates playout. A new VAD boundary invalidates
// the previous reply's success and its loopback exit timer.
#[derive(Default)]
pub struct Delivery {
    turns: std::collections::HashSet<String>,
    pub last: Option<Instant>,
}

impl Delivery {
    pub fn begin(&mut self, id: &str) -> bool {
        if id.is_empty() || id.len() > 256 || !self.turns.insert(id.to_owned()) {
            return false;
        }
        self.last = None;
        true
    }

    pub fn inspect(&mut self, now: Instant, peak: u64) -> bool {
        peak > 80 && self.last.replace(now).is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_new_speaker_peak_confirms_the_interrupted_reply() {
        let now = Instant::now();
        let mut call = Delivery::default();
        assert!(call.begin("a"));
        assert!(call.inspect(now, 81));
        assert!(call.begin("b"));
        assert!(!call.inspect(now, 0));
        assert!(call.last.is_none());
        assert!(call.inspect(now, 900));
        assert!(!call.begin("a"));
        assert!(!call.begin("b"));
        assert!(!call.inspect(now, 900));
        assert_eq!(call.last, Some(now));
        assert!(Delivery::default().begin("a"));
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
