use super::{Call, Status, mpsc};
use std::time::{Duration, Instant};
use crate::voice::turns::{SpeechId, Speaker, Spoke};
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

pub(super) struct ReadingReply {
    pub(super) speaker: Box<dyn Speaker>,
    pub(super) id: SpeechId,
    pub(super) line: Option<String>,
    pub(super) since: Instant,
}

impl Drop for ReadingReply {
    fn drop(&mut self) { self.speaker.stop(self.id); }
}

impl ReadingReply {
    pub(super) fn step(&mut self, granted: &AtomicBool, cancelled: &AtomicBool, language: &str) -> Option<Status> {
        // Waiting for remote audio to drain must not consume playback time.
        // Keep a finite watchdog for a missing mute acknowledgement or completion.
        let budget = if self.line.is_some() { 22 } else { 60 };
        if self.since.elapsed() > Duration::from_secs(budget) { return Some(Status::Check) }
        if !granted.load(Ordering::Acquire) && self.line.is_some() { return None }
        if cancelled.load(Ordering::Acquire) { return None }
        if let Some(line) = self.line.take() {
            self.since = Instant::now();
            if self.speaker.speak(self.id, &line, language).is_err() {
                self.line = Some(line);
                return Some(Status::Check);
            }
        }
        let trace = crate::codex_bridge::subscription::assignment::tracing();
        if self.speaker.began().iter().any(|(id,_)| *id == self.id) && trace { println!("voice_reply_began"); }
        for (id, result) in self.speaker.poll() {
            if id != self.id { continue }
            if matches!(result, Spoke::Finished) {
                if trace { println!("voice_reply_finished"); }
                return Some(Status::Spoken);
            }
            return Some(Status::Check);
        }
        None
    }
}

// A realtime speech acknowledgement only says the server queued the
// text. Use the call's local reader for the window receipt, without also
// sending the result to the remote speaker. Only fixed statuses cross over.
pub(super) struct WindowTurn {
    pub(super) cancelled: Arc<AtomicBool>,
    pub(super) grant: Arc<AtomicBool>,
    pub(super) result: mpsc::Receiver<Status>,
    pub(super) notify: mpsc::SyncSender<Status>,
    pub(super) reading: Option<(ReadingReply, Status)>,
    pub(super) ru: bool,
    pub(super) settled: bool,
}

impl WindowTurn {
    pub(super) fn done(&mut self, config: &crate::config::VoiceConfig, id: SpeechId) -> bool {
        if self.cancelled.load(Ordering::Acquire) { return true }
        if let Some((reader, status)) = &mut self.reading {
            if reader.step(&self.grant, &self.cancelled, &config.language).is_none() { return false }
            // Fall back only before playback. Never repeat a partial answer.
            let notice = if reader.line.is_none() { Status::WindowFinished } else { *status };
            if !self.cancelled.load(Ordering::Acquire) {
                self.settled = self.notify.try_send(notice).is_ok();
            }
            return true;
        }
        let status = match self.result.try_recv() {
            Ok(reply) => reply,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(mpsc::TryRecvError::Disconnected) => return true,
        };
        if self.notify.try_send(Status::WindowReading).is_err() { return true }
        if self.cancelled.load(Ordering::Acquire) { return true }
        let mut speaker = crate::voice::turns::system_voice();
        speaker.call_voice(config);
        speaker.prepare();
        self.reading = Some((ReadingReply {
            speaker, id, line: Some(status.speech(self.ru)), since: Instant::now(),
        }, status));
        false
    }
}

impl Drop for WindowTurn {
    fn drop(&mut self) {
        // A delivered terminal receipt belongs to the dispatcher until it
        // drains it. Only an abandoned worker or reader withdraws the receipt.
        if !self.settled { self.cancelled.store(true, Ordering::Release); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::turns::NoVoice;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Output {
        started: Vec<SpeechId>,
        stopped: Vec<SpeechId>,
        events: Vec<(SpeechId, Spoke)>,
        refuse: bool,
    }

    struct Sink(Arc<Mutex<Output>>);

    impl Speaker for Sink {
        fn speak(&mut self, id: SpeechId, _: &str, _: &str) -> Result<(), NoVoice> {
            let mut out = self.0.lock().unwrap();
            if out.refuse { return Err(NoVoice::Unavailable) }
            out.started.push(id);
            Ok(())
        }

        fn stop(&mut self, id: SpeechId) { self.0.lock().unwrap().stopped.push(id); }
        fn poll(&mut self) -> Vec<(SpeechId, Spoke)> { std::mem::take(&mut self.0.lock().unwrap().events) }
        fn busy(&self) -> bool { false }
    }

    fn receipt(id: SpeechId, output: &Arc<Mutex<Output>>) -> (WindowTurn, mpsc::Receiver<Status>) {
        let (notify, notices) = mpsc::sync_channel(2);
        let (_, result) = mpsc::sync_channel(1);
        let reader = ReadingReply {
            speaker: Box::new(Sink(output.clone())), id, since: Instant::now(), line: Some("receipt".into()),
        };
        (WindowTurn {
            cancelled: Arc::default(), grant: Arc::default(), result, notify,
            reading: Some((reader, Status::Window(None))), ru: false, settled: false,
        }, notices)
    }

    #[test]
    fn interruption_before_and_during_playback_cannot_retire_another_call() {
        let output = Arc::new(Mutex::new(Output::default()));
        let config = crate::config::VoiceConfig::default();
        let a = SpeechId::in_reading(Call(37), 1);
        let b = SpeechId::in_reading(Call(91), 1);
        let (mut old, notices) = receipt(a, &output);
        assert!(!old.done(&config, a));
        old.cancelled.store(true, Ordering::Release);
        old.grant.store(true, Ordering::Release);
        assert!(old.done(&config, a));
        drop(old);
        assert!(notices.try_recv().is_err());
        assert!(output.lock().unwrap().started.is_empty());

        let (mut next, notices) = receipt(b, &output);
        next.grant.store(true, Ordering::Release);
        output.lock().unwrap().events.push((a, Spoke::Finished));
        assert!(!next.done(&config, b));
        let worker = next.cancelled.clone();
        drop(next);
        assert!(worker.load(Ordering::Acquire));
        assert!(notices.try_recv().is_err());
        let out = output.lock().unwrap();
        assert_eq!(out.started, [b]);
        assert_eq!(out.stopped, [a, b]);
    }

    #[test]
    fn missing_ack_and_missing_completion_have_independent_deadlines() {
        let output = Arc::new(Mutex::new(Output::default()));
        let config = crate::config::VoiceConfig::default();
        let id = SpeechId::in_reading(Call(12), 4);
        let (mut waiting, notices) = receipt(id, &output);
        waiting.reading.as_mut().unwrap().0.since -= Duration::from_secs(90);
        assert!(waiting.done(&config, id));
        assert_eq!(notices.try_recv().unwrap(), Status::Window(None));
        drop(waiting);

        let id = SpeechId::in_reading(Call(12), 5);
        let (mut live, notices) = receipt(id, &output);
        live.grant.store(true, Ordering::Release);
        assert!(!live.done(&config, id));
        live.reading.as_mut().unwrap().0.since -= Duration::from_secs(90);
        assert!(live.done(&config, id));
        drop(live);
        assert_eq!(notices.try_recv().unwrap(), Status::WindowFinished);
        assert_eq!(output.lock().unwrap().started, [id]);
    }

    #[test]
    fn only_failure_before_acceptance_can_transfer_the_receipt_to_remote_audio() {
        let output = Arc::new(Mutex::new(Output::default()));
        let config = crate::config::VoiceConfig::default();
        for (n, refuse) in [true, false, false].into_iter().enumerate() {
            let id = SpeechId::in_reading(Call(53), n as u32 + 1);
            let (mut turn, notices) = receipt(id, &output);
            turn.grant.store(true, Ordering::Release);
            output.lock().unwrap().refuse = refuse;
            if !refuse { output.lock().unwrap().events.push((id, Spoke::Cut)); }
            assert!(turn.done(&config, id));
            let cancelled = turn.cancelled.clone();
            drop(turn);
            assert!(!cancelled.load(Ordering::Acquire));
            assert_eq!(notices.try_recv().unwrap(), if refuse { Status::Window(None) } else { Status::WindowFinished });
            assert!(notices.try_recv().is_err());
        }
    }
}
