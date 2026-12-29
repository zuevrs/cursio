//! Scheduling for the dedicated subscription host. Remote audio goes through
//! WebRTC's echo reference. The system reader is outside that reference.
use std::sync::{atomic::{AtomicBool, Ordering}, mpsc::{Receiver, RecvTimeoutError}};
use std::time::{Duration, Instant};

pub(crate) fn receive<T>(input: &Receiver<T>, until: Instant, stop: &AtomicBool, failure: &'static str)
    -> Result<T, &'static str>
{
    receive_while(input, until, || stop.load(Ordering::Acquire), failure)
}

pub(crate) fn receive_while<T>(input: &Receiver<T>, until: Instant, cancelled: impl Fn() -> bool, failure: &'static str)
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

// A cancellation acknowledgement can be followed by a queued barge-in.
// Commit the latest completed order only at the empty edge of this call's
// transport. A batch boundary, disconnect or Stop cannot authorize work.
pub(crate) fn release<T>(pending: &mut Option<T>, drained: bool, cancelling: bool, stop: &AtomicBool) -> Option<T> {
    if stop.load(Ordering::Acquire) {
        *pending = None;
        return None;
    }
    if drained && !cancelling { pending.take() } else { None }
}

// The host acknowledges controls before it plays anything. Only an
// inspectAudio peak demonstrates playout. A new VAD boundary invalidates
// the previous reply's success and its loopback exit timer.
#[derive(Default)]
pub(crate) struct Delivery {
    turns: std::collections::HashSet<String>,
    pub(crate) last: Option<Instant>,
}

impl Delivery {
    pub(crate) fn begin(&mut self, id: &str) -> bool {
        if id.is_empty() || id.len() > 256 || !self.turns.insert(id.to_owned()) {
            return false;
        }
        self.last = None;
        true
    }

    pub(crate) fn inspect(&mut self, now: Instant, peak: u64) -> bool {
        peak > 80 && self.last.replace(now).is_none()
    }
}

/// Use the low end of recent device peaks instead of requiring digital silence.
/// Feed only the scheduling gate. WebRTC and the input meter keep the raw signal.
#[derive(Default)]
pub(crate) struct RoomTone {
    since: Option<Instant>,
    last: Option<Instant>,
    low: Option<u64>,
    threshold: u64,
}

impl RoomTone {
    pub(crate) fn active(&mut self, now: Instant, peak: u64, reading: bool) -> bool {
        if self.last.replace(now).is_some_and(|last| now.duration_since(last) > Duration::from_millis(240)) {
            self.since = None;
            self.low = None;
        }
        // Never learn the reader's own output or an interruption as room tone.
        if reading {
            self.since = None;
            self.low = None;
        } else {
            let low = self.low.get_or_insert(peak);
            *low = (*low).min(peak);
            if now.duration_since(*self.since.get_or_insert(now)) >= Duration::from_millis(1600) {
                self.threshold = low.saturating_mul(3).min(1024);
                self.since = None;
                self.low = None;
            }
        }
        peak > self.threshold.max(80)
    }
}

#[derive(Default)]
pub(crate) struct Playback {
    inspected: Option<Instant>,
    quiet_since: Option<Instant>,
    quiet: bool,
    onset: Option<Instant>,
    interrupted: bool,
}

impl Playback {
    /// Local speech is outside the peer's echo reference. Do not feed a
    /// window receipt back as a new command. Reopen on completion unless
    /// the person muted the call. Ordinary conversation stays duplex.
    pub(crate) fn gate_input(&self, manual: bool, reading: bool, window: bool) -> bool {
        manual || (window && self.grant(reading))
    }

    // Don't infer silence during a stalled inspection. Require consecutive
    // quiet samples before granting the local reader access to the speaker.
    pub(crate) fn sample(&mut self, now: Instant, speaker: u64, mic: u64, reading: bool) -> bool {
        // A missing interval proves neither continuous speech nor silence.
        // Keep an already playing reader until actual competing audio arrives.
        if self.inspected.replace(now).is_some_and(|last| now.duration_since(last) > Duration::from_millis(240)) {
            self.onset = None;
            self.quiet_since = None;
            if !reading { self.quiet = false; }
        }
        // Do not immediately mute the rest of the interruption for a
        // queued reader. Resume eligibility on the first quiet mic sample.
        self.interrupted &= mic > 80;
        if speaker > 80 {
            self.quiet = false;
            self.quiet_since = None;
        } else if now.duration_since(*self.quiet_since.get_or_insert(now)) >= Duration::from_millis(400) {
            self.quiet = true;
        }
        // Only interrupt the local reader. Codex handles remote barge-in
        // itself. Never route a peak as a transcript or a command.
        // A late remote frame preempts a running reader. Revoking capture
        // alone would let the system voice continue over the new answer.
        if reading && !self.quiet {
            // The competing speaker already stopped the reader. Its next
            // grant must not mute a simultaneous, continuing mic onset.
            self.interrupted = mic > 80;
            self.onset = None;
            return true;
        }
        if !reading || mic <= 80 {
            self.onset = None;
            return false;
        }
        if now.duration_since(*self.onset.get_or_insert(now)) < Duration::from_millis(70) {
            return false;
        }
        self.onset = None;
        self.interrupted = true;
        true
    }

    pub(crate) fn grant(&self, requested: bool) -> bool {
        requested && self.quiet && !self.interrupted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steady_device_noise_releases_the_reader_but_speech_still_interrupts() {
        let start = Instant::now();
        let mut room = RoomTone::default();
        let at = |ms| start + Duration::from_millis(ms);
        assert!(room.active(start, 180, false));
        assert!(room.active(at(900), 180, false));
        for n in 1..=16 { room.active(at(900 + n * 100), 180 + n, false); }
        assert!(!room.active(at(2600), 240, false));
        let mut reader = Playback::default();
        for n in 0..=4 { reader.sample(at(2600+n*100), 0, 0, false); }
        for ms in [3100, 3200] {
            assert!(room.active(at(ms), 900, true));
            assert_eq!(reader.sample(at(ms), 0, 900, true), ms == 3200);
        }
        assert!(!reader.grant(true));
        for n in 1..=20 { assert!(room.active(at(3200 + n * 100), 900, true)); }
    }

    #[test]
    fn only_a_granted_window_receipt_gates_capture_and_preserves_manual_mute() {
        let start = Instant::now();
        let mut reader = Playback::default();
        assert!(!reader.gate_input(false, true, true));
        for n in 0..=4 { reader.sample(start + Duration::from_millis(n*100), 0, 0, false); }
        assert!(!reader.gate_input(false, true, false));
        assert!(reader.gate_input(false, true, true));
        assert!(!reader.gate_input(false, false, true));
        assert!(reader.gate_input(true, false, false));
        assert!(reader.sample(start + Duration::from_millis(500), 900, 0, true));
        assert!(!reader.gate_input(false, true, true));
    }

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
    fn reader_cannot_remute_an_ongoing_interruption() {
        let mut reader = Playback::default();
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        for ms in [0, 200, 400] { reader.sample(at(ms), 0, 0, false); }
        assert!(!reader.sample(at(480), 0, 150, true));
        assert!(reader.sample(at(560), 0, 150, true));
        reader.sample(at(640), 0, 150, false);
        assert!(!reader.grant(true));
        reader.sample(at(720), 0, 0, false);
        assert!(reader.grant(true));
    }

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
        p.sample(at(1320), 0, 0, false);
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
    fn simultaneous_onset_keeps_capture_open_through_remote_silence() {
        let mut reader = Playback::default();
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        for ms in [0, 170, 340, 510] { reader.sample(at(ms), 0, 0, false); }
        assert!(reader.grant(true));
        assert!(reader.sample(at(610), 210, 360, true));
        for ms in [710, 860, 1030, 1190] {
            assert!(!reader.sample(at(ms), 0, 360, false));
            assert!(!reader.grant(true));
        }
        reader.sample(at(1270), 0, 0, false);
        assert!(reader.grant(true));
    }

    #[test]
    fn late_remote_output_preempts_once_and_restart_requires_quiet() {
        let start = Instant::now();
        let mut reader = Playback::default();
        assert!(!reader.grant(true));
        reader.sample(start, 0, 0, false);
        reader.sample(start + Duration::from_millis(200), 0, 0, false);
        reader.sample(start + Duration::from_millis(400), 0, 0, false);
        assert!(reader.grant(true));
        assert!(reader.sample(start + Duration::from_millis(480), 500, 0, true));
        assert!(!reader.grant(true));
        let other = Playback::default();
        assert!(!other.grant(true));
        assert!(!reader.sample(start + Duration::from_millis(560), 0, 0, false));
        assert!(!reader.grant(true));
        reader.sample(start + Duration::from_millis(760), 0, 0, false);
        reader.sample(start + Duration::from_millis(960), 0, 0, false);
        assert!(reader.grant(true));
        assert!(!other.grant(true));
    }

    #[test]
    fn queued_interruption_wins_over_ack_and_pending_work_is_call_local() {
        let (tx, rx) = std::sync::mpsc::channel();
        let stop = AtomicBool::new(false);
        let mut pending = Some(1);
        let mut other = Some(9);
        assert_eq!(release(&mut pending, true, true, &stop), None);
        for event in [None, Some(2), Some(3)] { tx.send(event).unwrap(); }
        while let Ok(event) = rx.try_recv() {
            if event.is_some() { pending = event; }
            assert_eq!(release(&mut pending, false, false, &stop), None);
        }
        assert_eq!(release(&mut pending, true, false, &stop), Some(3));
        assert_eq!(release(&mut pending, true, false, &stop), None);
        pending = Some(4);
        stop.store(true, Ordering::Release);
        assert_eq!(release(&mut pending, true, false, &stop), None);
        stop.store(false, Ordering::Release);
        assert_eq!(release(&mut pending, true, false, &stop), None);
        assert_eq!(release(&mut other, true, false, &stop), Some(9));
    }

    #[test]
    fn stalled_inspection_does_not_join_unrelated_peaks_or_grant_stale_quiet() {
        let mut reader = Playback::default();
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        for ms in [0, 200, 400] { reader.sample(at(ms), 0, 0, false); }
        assert!(reader.grant(true));
        reader.sample(at(36400), 0, 0, false);
        assert!(!reader.grant(true));
        for ms in [36600, 36800] { reader.sample(at(ms), 0, 0, false); }
        assert!(reader.grant(true));
        assert!(!reader.sample(at(36880), 0, 200, true));
        assert!(!reader.sample(at(38000), 0, 200, true));
        assert!(reader.sample(at(38080), 0, 200, true));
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
