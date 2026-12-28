//! One opt-in loopback socket per locally recognized question. Only its PCM
//! and the last fully played exchange in this conversation may be uploaded.
//! Playback and cancellation are local, regardless of bridge responsiveness.
mod pcm;
mod stream;
mod session;

use super::{CaptureId, SpeechId, loopback::Link, pcm_out::Output, Spoke, NoVoice};
use serde_json::json;
use std::net::{Shutdown, TcpStream};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

// The stream caps total decoded PCM separately. Reserve one slot per
// possible event so a burst cannot block the worker behind queued audio
// while an interruption waits on the wire.
const MAX_EVENTS: usize = 8192;
const RATE: usize = 24_000;
const IDLE: Duration = Duration::from_secs(15);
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
        // A bridge may namespace installed models. Link escapes the whole ID
        // as a single query value. Neither field can supply a host or options.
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
    pub pending: Option<Reply>,
    pub unverified: Option<CaptureId>,
    pub ready: Option<(SpeechId, Reply)>,
    current: Option<SpeechId>,
    stop: Option<SpeechId>,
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
        self.cancel();
        for (_, tap) in [self.capture.take(), self.watch.take()].into_iter().flatten() {
            tap.discard();
        }
    }

    pub(super) fn schedule(&mut self, id: SpeechId, reply: Reply) {
        self.ready = Some((id, reply));
        self.current = Some(id);
    }

    pub(super) fn cancel(&mut self) {
        self.pending = None;
        self.ready = None;
        // Once playback starts, the driver owns the worker and device.
        if let Some(id) = self.current.take() { self.stop = Some(id); }
    }

    pub(super) fn stopping(&self, id: SpeechId) -> bool {
        self.stop == Some(id)
    }

    pub(super) fn stop_speech(&mut self, talking: Option<SpeechId>) -> bool {
        if self.current != talking { self.current = None }
        self.stop.take().is_some_and(|id| Some(id) == talking)
    }
}

enum Packet {
    Audio(Vec<u8>),
    Done(String, mpsc::Sender<()>),
}

#[derive(Default)]
struct Active {
    canceled: bool,
    responding: bool,
    stopped: Option<Spoke>,
    delivered: bool,
    played_ms: usize,
    socket: Option<TcpStream>,
}

impl Active {
    fn check(&self) -> Result<(), Spoke> {
        if self.canceled { return Err(Spoke::Cut) }
        if let Some(reason) = &self.stopped { return Err(reason.clone()) }
        Ok(())
    }
}

pub(super) struct Reply {
    pub question: String,
    active: Arc<Mutex<Active>>,
    events: mpsc::Receiver<Packet>,
    first: Option<Vec<u8>>,
    until: Instant,
}

impl Drop for Reply {
    fn drop(&mut self) {
        if let Ok(mut a) = self.active.lock() {
            a.canceled = true;
            if let Some(socket) = a.socket.take() {
                // Wake a blocked read, preserving the worker's ability to cancel.
                let _ = socket.shutdown(if a.responding { Shutdown::Read } else { Shutdown::Both });
            }
        }
    }
}

impl Reply {
    fn check(&self) -> Result<(), Spoke> {
        self.active.lock().map_err(|_| Spoke::Failed(NoVoice::Unavailable))?.check()
    }

    pub(super) fn cut(&self) -> bool {
        matches!(self.check(), Err(Spoke::Cut))
    }

    pub(super) fn start(endpoint: Endpoint, question: &str, tap: Option<Tap>, previous: Option<(String, String)>) -> Self {
        let (send, events) = mpsc::sync_channel(MAX_EVENTS);
        let active = Arc::new(Mutex::new(Active::default()));
        let worker = active.clone();
        let until = Instant::now() + IDLE;
        let _ = std::thread::Builder::new().name("voice-audio".into()).spawn(move || {
            if let Some(samples) = tap.and_then(Tap::finish) {
                if exchange(endpoint, samples, previous, worker.clone(), until, send).is_none()
                    && let Ok(mut state) = worker.lock()
                {
                    state.stopped.get_or_insert(Spoke::Failed(NoVoice::Unavailable));
                }
            }
        });
        Self { question: question.into(), active, events, first: None, until }
    }

    pub(super) fn ready(&mut self) -> Option<bool> {
        if Instant::now() >= self.until || self.check().is_err() { return Some(false) }
        if self.first.is_some() { return Some(true) }
        match self.events.try_recv() {
            Ok(Packet::Audio(bytes)) => { self.first = Some(bytes); Some(true) }
            Err(mpsc::TryRecvError::Empty) => None,
            _ => Some(false),
        }
    }
}

fn exchange(endpoint: Endpoint, samples: Vec<i16>, previous: Option<(String, String)>, active: Arc<Mutex<Active>>,
    until: Instant, send: mpsc::SyncSender<Packet>) -> Option<()>
{
    let audible = |v: &i16| v.unsigned_abs() > 96;
    let start = samples.iter().position(audible)?.saturating_sub(RATE / 3);
    let last = samples.iter().rposition(audible)? + 1;
    let end = (last + RATE / 4).min(samples.len());
    if end - start < RATE / 10 || active.lock().ok()?.canceled { return None }
    let mut link = Link::connect(endpoint.port, &endpoint.model, until)?;
    {
        let mut a = active.lock().ok()?;
        if a.canceled { return None }
        a.socket = Some(link.socket()?);
    }
    let silence_ms = session::configure(&mut link, &endpoint)?;
    if active.lock().ok()?.canceled { return None }
    if let Some((q, a)) = previous {
        for (role, kind, text) in [("user","input_text",q), ("assistant","output_text",a)] {
            if active.lock().ok()?.canceled || text.len() > 16384 { return None }
            link.send(&json!({"type":"conversation.item.create","item":{"type":"message","role":role,
                "content":[{"type":kind,"text":text}]}}))?;
        }
    }
    session::upload(&mut link, &samples[start..end], last - start, silence_ms, &active)?;
    {
        let mut a = active.lock().ok()?;
        if a.canceled { return None }
        a.responding = true;
    }
    output(&mut link, &active, until, send)
}

fn output(link: &mut Link, active: &Mutex<Active>, until: Instant, send: mpsc::SyncSender<Packet>) -> Option<()> {
    let mut stream = stream::Stream::default();
    let result = (|| {
        let mut limit = Instant::now() + Duration::from_secs(31);
        let mut idle = until;
        let mut draining: Option<mpsc::Receiver<()>> = None;
        for _ in 0..MAX_EVENTS {
            if active.lock().ok()?.canceled { return None }
            link.deadline(limit.min(idle));
            let Some(event) = link.read() else {
                // A one-shot bridge can close normally after both terminals.
                // Keep the truncation handle alive until the local queue ends.
                let _ = draining?.recv_timeout(limit.saturating_duration_since(Instant::now()));
                return Some(())
            };
            if stream.stop_playback(&event) {
                active.lock().ok()?.stopped = Some(Spoke::Cut);
                return None
            }
            if draining.is_some() {
                // No late audio or new generation can join this reply.
                if stream.failed(&event)
                    || matches!(event["type"].as_str(), Some("response.created" | "session.created" | "session.updated"))
                {
                    return None
                }
                continue
            }
            let before = stream.audio_bytes();
            let finished = stream.receive(&event, &send)?;
            if stream.audio_bytes() != before {
                idle = Instant::now() + IDLE;
            }
            if finished {
                // Keep the write half available while already generated audio drains.
                let (hold, released) = mpsc::channel();
                send.send(Packet::Done(stream.answer(), hold)).ok()?;
                // Reply::drop wakes read on local stop or confirmed delivery.
                // Generation may consume its whole budget. A separate bounded
                // drain covers the full 15 seconds of permitted PCM plus device latency.
                limit = Instant::now() + Duration::from_secs(20);
                draining = Some(released);
                idle = limit;
            }
        }
        None
    })();
    let state = {
        let mut a = active.lock().ok()?;
        a.socket = None;
        if result.is_none() { a.stopped.get_or_insert(Spoke::Failed(NoVoice::Unavailable)); }
        (a.delivered, a.played_ms)
    };
    if !state.0 {
        // Only this worker writes frames. Local silence never waits for the bridge.
        link.deadline(Instant::now() + Duration::from_millis(250));
        stream.interrupt(state.1, |event| { let _ = link.send(&event); });
    }
    result
}

pub(super) struct Playing {
    pub id: SpeechId,
    reply: Reply,
    player: Output,
    done: Option<(String, mpsc::Sender<()>)>,
}

impl Playing {
    pub fn start(id: SpeechId, mut reply: Reply) -> Result<Self, Spoke> {
        reply.check()?;
        reply.until = Instant::now() + Duration::from_secs(31);
        let mut player = Output::new().ok_or(Spoke::Failed(NoVoice::Unavailable))?;
        let first = reply.first.take().ok_or(Spoke::Failed(NoVoice::Unavailable))?;
        reply.check()?;
        if !player.push(&first) { return Err(Spoke::Failed(NoVoice::Unavailable)) }
        Ok(Self { id, reply, player, done: None })
    }

    pub fn poll(&mut self) -> Option<(Spoke, Option<(String, String)>)> {
        let failed = || Some((Spoke::Failed(NoVoice::Unavailable), None));
        if let Err(how) = self.reply.check() { return Some((how, None)) }
        if self.done.is_none() {
            if Instant::now() >= self.reply.until { return failed() }
            if self.player.stalled() { return failed() }
            let mut pcm = Vec::new();
            for _ in 0..16 {
                match self.reply.events.try_recv() {
                    Ok(Packet::Audio(data)) if pcm.is_empty() => pcm = data,
                    Ok(Packet::Audio(data)) => pcm.extend(data),
                    Ok(Packet::Done(text, hold)) => { self.done = Some((text, hold)); break }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        return Some((self.reply.check().err().unwrap_or(Spoke::Failed(NoVoice::Unavailable)), None))
                    }
                }
            }
            if let Err(how) = self.reply.check() { return Some((how, None)) }
            if !pcm.is_empty() && !self.player.push(&pcm) { return failed() }
            if self.done.is_none() { return None }
        }
        if self.player.busy() { return None }
        if self.player.failed() { return failed() }
        let (text, _hold) = self.done.take()?;
        let Ok(mut a) = self.reply.active.lock() else { return failed() };
        if let Err(how) = a.check() { return Some((how, None)) }
        a.delivered = true;
        Some((Spoke::Finished, Some((self.reply.question.clone(), text))))
    }
}

impl Drop for Playing {
    fn drop(&mut self) {
        if let Ok(mut a) = self.reply.active.lock() && !a.delivered {
            a.played_ms = self.player.played_ms();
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
    fn changing_the_local_target_revokes_only_its_own_microphone_and_speech() {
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
        let speech = SpeechId::new(id.call(), 2);
        let other_speech = SpeechId::new(b.capture.as_ref().unwrap().0.call(), 2);
        let reply = || {
            let (_, events) = mpsc::channel();
            Reply {
                question: String::new(), events, active: Default::default(), first: None,
                until: Instant::now() + IDLE,
            }
        };
        a.schedule(speech, reply());
        b.schedule(other_speech, reply());
        let old_worker = a.ready.as_ref().unwrap().1.active.clone();
        assert!(a.configure(6100, "small", "bass"));
        assert!(old_worker.lock().unwrap().canceled);
        assert!(a.ready.is_none());
        assert_eq!(b.ready.as_ref().map(|(id, _)| *id), Some(other_speech));
        assert!(a.stopping(speech));
        assert!(!a.stopping(other_speech));
        assert!(a.stop_speech(Some(speech)));
        assert!(!a.stop_speech(Some(speech)));
        assert!(!b.stop_speech(Some(other_speech)));
        assert_eq!(b.current, Some(other_speech));
        callback.push(44100., &[0.4; 160]);
        assert!(callback.finish().is_none());
        assert_eq!(second.finish().unwrap().len(), 100);
        assert!(a.configure(6100, "invalid?query", ""));
        assert!(a.selected && a.endpoint.is_none());
        assert!(a.configure(0, "", ""));
        assert!(!a.selected);
    }

    #[test]
    fn buffered_audio_cannot_reopen_a_cut_reply_or_poison_a_second_call() {
        let queued = || {
            let (send, events) = mpsc::sync_channel(2);
            send.send(Packet::Audio(vec![1, 0])).unwrap();
            let (hold, _released) = mpsc::channel();
            send.send(Packet::Done(String::new(), hold)).unwrap();
            Reply {
                question: String::new(), active: Default::default(), events, first: None,
                until: Instant::now() + IDLE,
            }
        };
        let mut old = queued();
        let mut other = queued();
        assert_eq!(old.ready(), Some(true));
        let epoch = old.active.clone();
        epoch.lock().unwrap().stopped = Some(Spoke::Cut);
        assert_eq!(old.ready(), Some(false));
        let id = SpeechId::new(super::super::Call::next(), 1);
        assert!(matches!(Playing::start(id, old), Err(Spoke::Cut)));
        let mut next = queued();
        assert!(epoch.lock().unwrap().canceled);
        assert_eq!(next.ready(), Some(true));
        assert_eq!(other.ready(), Some(true));
        other.active.lock().unwrap().stopped = Some(Spoke::Failed(NoVoice::Unavailable));
        assert_eq!(other.ready(), Some(false));
        assert!(!other.cut());
        assert_eq!(next.ready(), Some(true));
    }

    #[test]
    fn canceled_questions_close_their_own_transport() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let socket = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut client, _) = listener.accept().unwrap();
        client.set_read_timeout(Some(crate::testkit::slack_for(Duration::from_secs(1)))).unwrap();
        let active = Arc::new(Mutex::new(Active { socket: Some(socket), ..Active::default() }));
        let (_, events) = mpsc::channel();
        drop(Reply { question: String::new(), active: active.clone(), events, until: Instant::now(), first: None });
        assert!(active.lock().unwrap().canceled);
        assert_eq!(std::io::Read::read(&mut client, &mut [0u8]).unwrap(), 0);
    }
}
