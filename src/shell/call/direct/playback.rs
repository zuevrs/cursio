use super::{Call, Status, mpsc};
use std::time::{Duration, Instant};
use crate::voice::turns::{SpeechId, Speaker, Spoke};
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

// Discover the voice while the Thread or the selected window is working.
// No audio is sent until the dispatcher grants this particular request.
fn prepare_speaker(config: &crate::config::VoiceConfig) -> Box<dyn Speaker> {
    let mut speaker = crate::voice::turns::system_voice();
    speaker.call_voice(config);
    speaker.prepare();
    speaker
}

// Capture the same counter the Voice strip uses before dispatch. A stale
// label from another call, grant or intervening action is never a receipt.
#[derive(Clone, PartialEq, Eq)]
struct WindowStamp {
    owner: String,
    call: u64,
    grant: (u64, u64),
    before: u64,
}

impl WindowStamp {
    fn capture() -> Option<Self> {
        crate::screen::attended_ui::with(|ui| {
            let owner = ui.owner()?;
            let call = ui.call_of(owner)?;
            let grant = ui.voice_grant(owner, call)?;
            let (_, before) = ui.readback_stamp(owner)?;
            Some(Self { owner: owner.to_owned(), call, grant, before })
        })
    }

    fn changed(&self, id: SpeechId, count: u8) -> Option<String> {
        if id.call() != Call(self.call) || count == 0 { return None }
        crate::screen::attended_ui::with(|ui| {
            if ui.voice_grant(&self.owner, self.call) != Some(self.grant) { return None }
            let (after, label) = ui.changed_button(&self.owner);
            if self.before.checked_add(u64::from(count)) != Some(after) { return None }
            label.filter(|s| !s.trim().is_empty() && s.len() <= 120 && !s.contains(char::is_control))
        })
    }
}

pub(super) struct Prepared {
    speaker: Box<dyn Speaker>,
    stamp: Option<WindowStamp>,
}

pub(super) fn prepare(config: &crate::config::VoiceConfig) -> Prepared {
    Prepared { speaker: prepare_speaker(config), stamp: WindowStamp::capture() }
}

fn local_receipt(status: Status, ru: bool, label: Option<&str>) -> String {
    if let (Status::Window(Some(n)), Some(title)) = (status, label) && n > 0 {
        let last = super::super::pressed::words(if ru { "ru" } else { "en" }, title, Some(true));
        if n == 1 { return last }
        return format!("{} {last}", status.speech(ru))
    }
    status.speech(ru)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Playback {
    Waiting,
    Accepted,
    Started,
    Finished,
    Cut,
    Failed,
    TimedOut,
}

pub(super) struct ReadingReply {
    speaker: Box<dyn Speaker>,
    id: SpeechId,
    line: String,
    phase: Playback,
    accepted: bool,
    since: Instant,
    // Removing an active reader (including revoking its speech service)
    // is a cut. Retire that request before any later completion can win.
    on_cut: Option<mpsc::SyncSender<Status>>,
}

impl Drop for ReadingReply {
    fn drop(&mut self) {
        self.speaker.stop(self.id);
        if let Some(tx) = self.on_cut.take() { let _ = tx.try_send(Status::WindowCut); }
    }
}

impl ReadingReply {
    fn new(speaker: Box<dyn Speaker>, id: SpeechId, line: String) -> Self {
        Self { speaker, id, line, since: Instant::now(), phase: Playback::Waiting, accepted: false, on_cut: None }
    }

    pub(super) fn replace_line(&mut self, line: String) {
        if self.phase == Playback::Waiting && !line.trim().is_empty() {
            self.line = line;
        }
    }

    fn step(&mut self, granted: &AtomicBool, cancelled: &AtomicBool, language: &str) -> Playback {
        use Playback::*;
        if !matches!(self.phase, Waiting | Accepted | Started) { return self.phase }
        let budget = if self.phase == Waiting { 22 } else { 60 };
        if cancelled.load(Ordering::Acquire) {
            self.phase = Cut;
        } else if self.since.elapsed() >= Duration::from_secs(budget) {
            self.phase = TimedOut;
        } else if !granted.load(Ordering::Acquire) {
            if self.phase != Waiting { self.phase = Cut; }
        } else {
            if self.phase == Waiting {
                self.since = Instant::now();
                if self.speaker.speak(self.id, &self.line, language).is_err() {
                    self.phase = Failed;
                    return Failed
                }
                self.accepted = true;
                self.phase = Accepted;
            }
            let trace = crate::codex_bridge::subscription::assignment::tracing();
            if self.speaker.began().iter().any(|(id,_)| *id == self.id) {
                self.phase = Started;
                if trace { println!("voice_reply_began"); }
            }
            for (id, result) in self.speaker.poll() {
                if id != self.id { continue }
                self.phase = match result {
                    Spoke::Finished => Finished,
                    Spoke::Cut => Cut,
                    Spoke::Failed(_) => Failed,
                };
                if trace && self.phase == Finished { println!("voice_reply_finished"); }
                break
            }
        }
        self.phase
    }
}

// A single grant spans the sentences of a Thread reply. The bridge keeps
// listening for barge-in. Only the terminal status releases the request.
#[derive(Default)]
pub(super) struct ThreadSpeech {
    queue: crate::voice::turns::SentenceQueue,
    reading: Option<ReadingReply>,
    requested: bool,
    ru: bool,
    prepared: Option<Box<dyn Speaker>>,
    pub(super) finished: bool,
}

impl ThreadSpeech {
    pub(super) fn new(config: &crate::config::VoiceConfig, ru: bool) -> Self {
        Self { ru, prepared: Some(prepare_speaker(config)), ..Self::default() }
    }

    pub(super) fn stop(&mut self) -> bool {
        self.queue = Default::default();
        self.reading.take().is_some() || self.requested
    }

    pub(super) fn request(&mut self) -> Option<Status> {
        if self.requested { return None }
        self.requested = true;
        Some(Status::Local)
    }

    pub(super) fn observe(&mut self, response: super::delivery::Response) -> Option<Status> {
        use super::delivery::{Response, line};
        let prefix = match response {
            Response::Wait => return None,
            // The dispatcher silences remote announcements during a local
            // grant. Use this same output for the on-screen permission cue.
            Response::Signal(Status::Approval) if self.requested => {
                self.stop();
                Status::Approval.speech(self.ru)
            }
            Response::Signal(status) => {
                self.stop();
                return Some(status);
            }
            Response::Withdraw => {
                self.stop();
                return None;
            }
            Response::Stream(text) => text,
            Response::Read(text) => {
                self.finished = true;
                line(&text)
            }
        };
        if !prefix.starts_with(self.queue.spoken()) { self.stop(); }
        self.queue.update(prefix);
        None
    }

    pub(super) fn step(&mut self, config: &crate::config::VoiceConfig, granted: &AtomicBool, cancelled: &AtomicBool,
        call: Call, count: &mut u32) -> Option<Status> {
        if cancelled.load(Ordering::Acquire) { return None }
        if self.reading.is_some() {
            let result = self.poll(granted, cancelled, &config.language)?;
            if result != Status::Spoken { return Some(result) }
        }
        let Some(line) = self.queue.next() else {
            self.reading = None;
            return self.finished.then_some(Status::Spoken);
        };
        *count += 1;
        let id = SpeechId::in_reading(call, *count);
        let request = self.request();
        let reader = self.reading.get_or_insert_with(|| {
            let speaker = self.prepared.take().unwrap_or_else(|| prepare_speaker(config));
            ReadingReply::new(speaker, id, String::new())
        });
        reader.id = id;
        reader.line = line;
        reader.phase = Playback::Waiting;
        reader.accepted = false;
        reader.since = Instant::now();
        if request.is_some() { return request }
        // No extra UI beat between sentences on an already granted output.
        match self.poll(granted, cancelled, &config.language) {
            Some(Status::Spoken) => { self.reading = None; None }
            other => other,
        }
    }

    fn poll(&mut self, granted: &AtomicBool, cancelled: &AtomicBool, language: &str) -> Option<Status> {
        let reader = self.reading.as_mut()?;
        let waiting = reader.phase == Playback::Waiting;
        match reader.step(granted, cancelled, language) {
            Playback::Waiting | Playback::Accepted | Playback::Started => None,
            Playback::Finished => Some(Status::Spoken),
            _ if !self.finished => {
                // Leave the final answer subscribed. Only retry a prefix
                // rejected synchronously, before the speaker took ownership.
                if waiting && !reader.accepted { self.queue = Default::default(); }
                self.reading = None;
                None
            }
            _ => Some(Status::Check),
        }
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
    pub(super) prepared: Option<Prepared>,
    pub(super) ru: bool,
    pub(super) settled: bool,
}

impl WindowTurn {
    pub(super) fn done(&mut self, config: &crate::config::VoiceConfig, id: SpeechId) -> bool {
        if self.cancelled.load(Ordering::Acquire) { return true }
        if let Some((reader, status)) = &mut self.reading {
            let notice = match reader.step(&self.grant, &self.cancelled, &config.language) {
                Playback::Waiting | Playback::Accepted | Playback::Started => return false,
                Playback::Finished => Status::WindowFinished,
                Playback::Cut => Status::WindowCut,
                Playback::TimedOut => Status::WindowTimedOut,
                Playback::Failed if !reader.accepted => *status,
                Playback::Failed => Status::WindowFailed,
            };
            reader.on_cut = None;
            // Stop the local speaker before releasing the remote output.
            self.reading = None;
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
        let Some(receipt) = status.window_receipt() else { return true };
        if self.notify.try_send(Status::WindowReading(receipt)).is_err() { return true }
        if self.cancelled.load(Ordering::Acquire) { return true }
        let prepared = self.prepared.take().unwrap_or_else(|| Prepared { speaker: prepare_speaker(config), stamp: None });
        let label = match (status, prepared.stamp) {
            (Status::Window(Some(count)), Some(stamp)) => stamp.changed(id, count),
            _ => None,
        };
        let mut reader = ReadingReply::new(prepared.speaker, id, local_receipt(status, self.ru, label.as_deref()));
        reader.on_cut = Some(self.notify.clone());
        self.reading = Some((reader, status));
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
        lines: Vec<String>,
        stopped: Vec<SpeechId>,
        events: Vec<(SpeechId, Spoke)>,
        began: Vec<(SpeechId, Instant)>,
        refuse: bool,
    }

    struct Sink(Arc<Mutex<Output>>);

    impl Speaker for Sink {
        fn speak(&mut self, id: SpeechId, text: &str, _: &str) -> Result<(), NoVoice> {
            let mut out = self.0.lock().unwrap();
            if out.refuse { return Err(NoVoice::Unavailable) }
            out.started.push(id);
            out.lines.push(text.to_string());
            Ok(())
        }

        fn stop(&mut self, id: SpeechId) { self.0.lock().unwrap().stopped.push(id); }
        fn began(&mut self) -> Vec<(SpeechId, Instant)> { std::mem::take(&mut self.0.lock().unwrap().began) }
        fn poll(&mut self) -> Vec<(SpeechId, Spoke)> { std::mem::take(&mut self.0.lock().unwrap().events) }
        fn busy(&self) -> bool { false }
    }

    fn receipt(id: SpeechId, output: &Arc<Mutex<Output>>) -> (WindowTurn, mpsc::Receiver<Status>) {
        let (notify, notices) = mpsc::sync_channel(2);
        let (_, result) = mpsc::sync_channel(1);
        let reader = ReadingReply::new(Box::new(Sink(output.clone())), id, "receipt".into());
        (WindowTurn {
            cancelled: Arc::default(), grant: Arc::default(), result, notify,
            reading: Some((reader, Status::Window(None))), prepared: None, ru: false, settled: false,
        }, notices)
    }

    #[test]
    fn weather_tool_reads_only_the_clean_final_once_unless_spoken_or_interrupted() {
        use super::super::delivery::{Reply, Response, batch};
        use crate::chat::{Event, How};
        use crate::voice::turns::TurnId;
        use crate::voice::turns::tests::fixtures::{done, tool};
        let call = Call(83);
        let config = crate::config::VoiceConfig::default();
        for (voiced, interrupted) in [(None, false), (Some(true), false), (Some(false), false), (None, true)] {
            let output = Arc::new(Mutex::new(Output::default()));
            let mut speech = ThreadSpeech { prepared: Some(Box::new(Sink(output.clone()))), ..Default::default() };
            let mut tap = Reply::new(TurnId::for_direct(call, 1), "weather", false);
            let mut last = Instant::now();
            let mut count = 0;
            let grant = AtomicBool::new(false);
            let cancelled = AtomicBool::new(false);
            let mut events = vec![Event::User { text: "weather".into(), queued: false, files: vec![] }, Event::Started];
            events.extend(tool("forecast"));
            if let Some(ok) = voiced {
                events.push(Event::ToolBegan {
                    id: "speech".into(), title: "Tool: cursio/voice_speak".into(), kind: "other".into(),
                    parent: None, agent: None, args: None,
                });
                assert_eq!(batch(&mut tap, &events, None, &mut last, Instant::now(), false, || false), Response::Wait);
                assert!(tap.speaking());
                assert_eq!(speech.request(), Some(Status::Local));
                grant.store(true, Ordering::Release);
                events = vec![Event::ToolEnded { id: "speech".into(), title: String::new(), ok, stopped: false, details: vec![] }];
            }
            events.push(Event::Said { text: "It is **sunny**.".into(), fresh: true });
            let interim = batch(&mut tap, &events, None, &mut last, Instant::now(), false, || false);
            assert!(!tap.speaking());
            assert_eq!(speech.observe(interim), None);
            assert_eq!(speech.step(&config, &grant, &cancelled, call, &mut count), None);
            let end = [done(How::Fine), done(How::Fine)];
            let response = batch(&mut tap, &end, None, &mut last, Instant::now(), false, || false);
            assert_eq!(batch(&mut tap, &end, None, &mut last, Instant::now(), false, || false), Response::Wait);
            if voiced == Some(true) {
                assert_eq!(speech.observe(response), Some(Status::Spoken));
                assert!(output.lock().unwrap().started.is_empty());
                continue;
            }
            assert_eq!(speech.observe(response), None);
            if voiced.is_none() {
                assert_eq!(speech.step(&config, &grant, &cancelled, call, &mut count), Some(Status::Local));
            }
            cancelled.store(interrupted, Ordering::Release);
            grant.store(true, Ordering::Release);
            assert_eq!(speech.step(&config, &grant, &cancelled, call, &mut count), None);
            if interrupted {
                assert!(output.lock().unwrap().started.is_empty());
            } else {
                output.lock().unwrap().events.push((SpeechId::in_reading(call, 1), Spoke::Finished));
                assert_eq!(speech.step(&config, &grant, &cancelled, call, &mut count), Some(Status::Spoken));
                assert_eq!(output.lock().unwrap().lines, ["It is sunny."]);
            }
        }
    }

    #[test]
    fn rejected_progress_keeps_the_grant_for_the_final_reply() {
        use super::super::delivery::Response;
        let output = Arc::new(Mutex::new(Output { refuse: true, ..Default::default() }));
        let mut speech = ThreadSpeech { prepared: Some(Box::new(Sink(output.clone()))), ..Default::default() };
        let config = crate::config::VoiceConfig::default();
        let grant = AtomicBool::new(true);
        let cancelled = AtomicBool::new(false);
        let mut count = 0;
        speech.observe(Response::Stream("Checking.".into()));
        assert_eq!(speech.step(&config, &grant, &cancelled, Call(5), &mut count), Some(Status::Local));
        assert_eq!(speech.step(&config, &grant, &cancelled, Call(5), &mut count), None);
        output.lock().unwrap().refuse = false;
        speech.prepared = Some(Box::new(Sink(output.clone())));
        speech.observe(Response::Read("Sunny.".into()));
        assert_eq!(speech.step(&config, &grant, &cancelled, Call(5), &mut count), None);
        assert_eq!(output.lock().unwrap().lines, ["Sunny."]);
    }

    #[test]
    fn one_playback_grant_drains_the_stream_once_and_releases_the_call() {
        use super::super::delivery::Response;
        let output = Arc::new(Mutex::new(Output::default()));
        let mut speech = ThreadSpeech { prepared: Some(Box::new(Sink(output.clone()))), ..Default::default() };
        let config = crate::config::VoiceConfig::default();
        let call = Call(71);
        let mut count = 0;
        let grant = AtomicBool::new(false);
        let cancelled = AtomicBool::new(false);
        speech.observe(Response::Stream("First.".into()));
        let first = SpeechId::in_reading(call, 1);
        assert_eq!(speech.step(&config, &grant, &cancelled, call, &mut count), Some(Status::Local));
        assert_eq!(speech.step(&config, &grant, &cancelled, call, &mut count), None);
        assert!(output.lock().unwrap().started.is_empty());
        grant.store(true, Ordering::Release);
        assert_eq!(speech.step(&config, &grant, &cancelled, call, &mut count), None);
        speech.observe(Response::Stream("First. Second.".into()));
        output.lock().unwrap().events.push((first, Spoke::Finished));
        assert_eq!(speech.step(&config, &grant, &cancelled, call, &mut count), None);
        let second = SpeechId::in_reading(call, 2);
        assert_eq!(output.lock().unwrap().started, [first, second]);
        speech.observe(Response::Read("First. Second.".into()));
        output.lock().unwrap().events.push((second, Spoke::Finished));
        assert_eq!(speech.step(&config, &grant, &cancelled, call, &mut count), Some(Status::Spoken));
        assert!(!cancelled.load(Ordering::Acquire));
        assert_eq!(count, 2);
    }

    #[test]
    fn an_approval_after_the_first_sentence_is_announced_without_finishing_the_job() {
        use super::super::delivery::Response;
        let mut speech = ThreadSpeech { requested: true, ..Default::default() };
        speech.observe(Response::Stream("A provisional answer.".into()));
        assert_eq!(speech.observe(Response::Signal(Status::Approval)), None);
        assert_eq!(speech.queue.next(), Some(Status::Approval.speech(false)));
        assert!(!speech.finished);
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
    fn only_the_local_verified_reading_includes_the_last_changed_control() {
        let name = "Birch";
        for status in [Status::Window(Some(1)), Status::Window(Some(3))] {
            assert!(local_receipt(status, false, Some(name)).contains(name));
            assert!(!status.speech(false).contains(name));
        }
        for status in [Status::Window(None), Status::Window(Some(0)), Status::WindowTitle(1), Status::WindowCovered(2)] {
            assert_eq!(local_receipt(status, false, Some(name)), status.speech(false));
        }
    }

    #[test]
    fn only_a_matching_finished_callback_can_complete_a_window_receipt() {
        let config = crate::config::VoiceConfig::default();
        for (began, event, expected) in [
            (false, Spoke::Failed(NoVoice::Unavailable), Status::WindowFailed),
            (true, Spoke::Failed(NoVoice::Unavailable), Status::WindowFailed),
            (true, Spoke::Cut, Status::WindowCut),
            (true, Spoke::Finished, Status::WindowFinished),
            (false, Spoke::Finished, Status::WindowFinished),
        ] {
            let output = Arc::new(Mutex::new(Output::default()));
            let id = SpeechId::in_reading(Call::next(), 1);
            let (mut turn, notices) = receipt(id, &output);
            let (send, result) = mpsc::sync_channel(1);
            turn.result = result;
            turn.reading = None;
            turn.prepared = Some(Prepared { speaker: Box::new(Sink(output.clone())), stamp: None });
            let status = Status::Window(Some(2));
            send.send(status).unwrap();
            assert!(!turn.done(&config, id));
            assert_eq!(notices.try_recv(), Ok(Status::WindowReading(status.window_receipt().unwrap())));
            assert!(output.lock().unwrap().started.is_empty());
            turn.grant.store(true, Ordering::Release);
            assert!(!turn.done(&config, id));
            assert_eq!(turn.reading.as_ref().unwrap().0.phase, Playback::Accepted);
            if began {
                output.lock().unwrap().began.push((id, Instant::now()));
                assert!(!turn.done(&config, id));
                assert_eq!(turn.reading.as_ref().unwrap().0.phase, Playback::Started);
            }
            output.lock().unwrap().events.extend([(id, event), (id, Spoke::Finished)]);
            assert!(turn.done(&config, id));
            assert_eq!(notices.try_recv(), Ok(expected));
            assert!(notices.try_recv().is_err());
            assert_eq!(output.lock().unwrap().lines, [status.speech(false)]);
        }
    }

    #[test]
    fn revoking_the_reader_reports_a_cut_before_a_late_completion() {
        let output = Arc::new(Mutex::new(Output::default()));
        let config = crate::config::VoiceConfig::default();
        let id = SpeechId::in_reading(Call::next(), 1);
        let (mut turn, notices) = receipt(id, &output);
        turn.reading.as_mut().unwrap().0.on_cut = Some(turn.notify.clone());
        turn.grant.store(true, Ordering::Release);
        assert!(!turn.done(&config, id));
        assert!(turn.reading.take().is_some());
        assert_eq!(notices.try_recv(), Ok(Status::WindowCut));
        assert_eq!(output.lock().unwrap().stopped, [id]);
    }

    #[test]
    fn missing_ack_and_missing_completion_have_independent_deadlines() {
        let output = Arc::new(Mutex::new(Output::default()));
        let config = crate::config::VoiceConfig::default();
        let id = SpeechId::in_reading(Call(12), 4);
        let (mut waiting, notices) = receipt(id, &output);
        waiting.reading.as_mut().unwrap().0.since -= Duration::from_secs(90);
        assert!(waiting.done(&config, id));
        assert_eq!(notices.try_recv().unwrap(), Status::WindowTimedOut);
        drop(waiting);

        let id = SpeechId::in_reading(Call(12), 5);
        let (mut live, notices) = receipt(id, &output);
        live.grant.store(true, Ordering::Release);
        assert!(!live.done(&config, id));
        output.lock().unwrap().began.push((id, Instant::now()));
        assert!(!live.done(&config, id));
        assert_eq!(live.reading.as_ref().unwrap().0.phase, Playback::Started);
        live.reading.as_mut().unwrap().0.since -= Duration::from_secs(90);
        assert!(live.done(&config, id));
        drop(live);
        // Acceptance alone never confirms a timed-out receipt.
        assert_eq!(notices.try_recv().unwrap(), Status::WindowTimedOut);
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
            assert_eq!(notices.try_recv().unwrap(), if refuse { Status::Window(None) } else { Status::WindowCut });
            assert!(notices.try_recv().is_err());
        }
    }
}
