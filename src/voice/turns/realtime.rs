//! Microphone capture and ownership across changes to the local voice target.
use super::{CaptureId, SpeechId};
use crate::codex_bridge::ws;
use crate::mcp::base64;
use serde_json::{Value, json};
use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::time::Instant;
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
pub(crate) struct Tap(Arc<Mutex<Samples>>, Arc<AtomicBool>);

impl Tap {
    // Area averaging across callback boundaries, including 44.1 kHz microphones.
    pub(crate) fn push(&self, rate: f64, samples: &[f32]) {
        let Ok(mut s) = self.0.try_lock() else {
            // Never play a silently truncated turn after a callback overrun.
            self.1.store(true, Ordering::Release);
            return;
        };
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

    fn drain(&self, last: bool) -> Option<Vec<i16>> {
        let mut s = self.0.lock().ok()?;
        if s.invalid || self.1.load(Ordering::Acquire) { return None }
        s.invalid = last;
        Some(std::mem::take(&mut s.data))
    }

    #[cfg(test)]
    fn finish(self) -> Option<Vec<i16>> {
        self.drain(true)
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
    pub reply: Option<SpeechId>,
    wire: Option<Wire>,
}

impl Lane {
    pub(super) fn configure(&mut self, port: u16, model: &str, voice: &str, supported: bool) -> bool {
        let endpoint = Endpoint::new(port, model, voice).filter(|_| supported);
        // Keep the explicit selection even for invalid IDs: a rejected voice
        // question must not silently change its destination to the Thread.
        let selected = port != 0 || !model.is_empty() || !voice.is_empty();
        if self.selected == selected && self.endpoint == endpoint { return false }
        self.selected = selected;
        self.endpoint = endpoint;
        self.revoke();
        true
    }

    pub(super) fn fail(&mut self) {
        if let Some(wire) = &self.wire { wire.signals.failed.store(true, Ordering::Release); }
        self.revoke();
    }

    pub(super) fn revoke(&mut self) {
        self.cancel();
        if let Some((_, tap)) = self.watch.take() { tap.discard(); }
        self.unverified = None;
    }
}

pub(super) fn supported(voice: &crate::config::VoiceConfig) -> bool {
    voice.on_device && crate::speech::providers::input(voice) == crate::speech::providers::Provider::System
}

#[derive(Default)]
struct Signals {
    stop: AtomicBool,
    ready: AtomicBool,
    failed: AtomicBool,
    check_only: bool,
}

// Settings can observe the last attempt without opening a microphone or a
// socket. Each attempt publishes its own flags, so late failures stay local.
static LAST: Mutex<Option<(Endpoint, Arc<Signals>)>> = Mutex::new(None);

pub(crate) enum Status { Invalid, Unchecked, Connecting, Live, Checked, Failed }

pub(crate) fn status(voice: &crate::config::VoiceConfig) -> Status {
    let Some(target) = Endpoint::new(voice.realtime_port, &voice.realtime_model, &voice.realtime_voice)
        .filter(|_| supported(voice)) else { return Status::Invalid };
    let Ok(last) = LAST.lock() else { return Status::Unchecked };
    let Some((_, state)) = last.as_ref().filter(|(endpoint, _)| endpoint == &target) else { return Status::Unchecked };
    if state.failed.load(Ordering::Acquire) { Status::Failed }
    else if state.stop.load(Ordering::Acquire) { Status::Unchecked }
    else if state.ready.load(Ordering::Acquire) {
        if state.check_only { Status::Checked } else { Status::Live }
    }
    else { Status::Connecting }
}

// A settings retry negotiates PCM and manual endpointing only. Capturing
// another question always requires returning to the paused call.
pub(crate) fn retry(voice: &crate::config::VoiceConfig) -> Option<impl FnOnce() + Send + 'static + use<>> {
    let target = Endpoint::new(voice.realtime_port, &voice.realtime_model, &voice.realtime_voice)?;
    if !supported(voice) { return None }
    let mut last = LAST.lock().ok()?;
    let (_, failed) = last.as_ref().filter(|(endpoint, _)| endpoint == &target)?;
    if !failed.failed.load(Ordering::Acquire) { return None }
    let state = Arc::new(Signals { check_only: true, ..Default::default() });
    *last = Some((target.clone(), state.clone()));
    Some(move || {
        let ok = connect(&target).and_then(|socket| {
            exchange(socket, &target, &mpsc::channel().1, &state, super::pcm_out::Reply::default())
        }).is_some();
        if !ok { state.failed.store(true, Ordering::Release); }
    })
}

impl Lane {
    // A replacement recognizer during grace continues the same socket, never a new question.
    pub(super) fn attach(&mut self, id: CaptureId, tap: Tap) {
        if self.wire.is_none() {
            self.wire = self.endpoint.clone().and_then(Wire::open);
        }
        self.capture = Some((id, tap));
    }

    pub(super) fn drain(&mut self, last: bool) -> Option<()> {
        let (_, tap) = self.capture.as_ref()?;
        let data = tap.drain(last)?;
        let wire = self.wire.as_mut()?;
        if !data.is_empty() {
            wire.samples += data.len();
            if wire.samples > MAX { return None }
            wire.send(Command::Audio(data))?;
        }
        if last { self.capture = None; }
        Some(())
    }

    pub(super) fn commit(&mut self, id: SpeechId) -> Option<()> {
        if self.reply.is_some() { return None }
        self.drain(true)?;
        let wire = self.wire.as_ref()?;
        if wire.samples == 0 { return None }
        wire.send(Command::Commit)?;
        self.reply = Some(id);
        Some(())
    }

    pub(super) fn cancel(&mut self) {
        self.wire = None;
        self.reply = None;
        if let Some((_, tap)) = self.capture.take() { tap.discard(); }
    }

    pub(super) fn poll(&mut self) -> Result<Option<SpeechId>, ()> {
        if self.capture.is_some() { self.drain(false).ok_or(())?; }
        let Some(wire) = self.wire.as_ref() else { return Ok(None) };
        match wire.ended.try_recv() {
            Err(TryRecvError::Empty) => Ok(None),
            Ok(true) if self.reply.is_some() => {
                self.wire = None;
                Ok(self.reply.take())
            }
            _ => Err(()),
        }
    }
}

enum Command { Audio(Vec<i16>), Commit }

// One connection and one output queue per utterance. A retired worker cannot
// return events to another capture, even if a server reuses its response ID.
struct Wire {
    commands: SyncSender<Command>,
    ended: Receiver<bool>,
    signals: Arc<Signals>,
    samples: usize,
}

impl Wire {
    fn open(endpoint: Endpoint) -> Option<Self> {
        let (commands, input) = mpsc::sync_channel(64);
        let (result, ended) = mpsc::channel();
        let signals = Arc::new(Signals::default());
        let state = signals.clone();
        if let Ok(mut last) = LAST.lock() { *last = Some((endpoint.clone(), signals.clone())); }
        let spawned = std::thread::Builder::new().name("voice-realtime".into()).spawn(move || {
            let ok = connect(&endpoint).and_then(|socket| {
                exchange(socket, &endpoint, &input, &state, super::pcm_out::Reply::default())
            }).is_some();
            if !ok && !state.stop.load(Ordering::Acquire) { state.failed.store(true, Ordering::Release); }
            let _ = result.send(ok);
        });
        if spawned.is_err() {
            signals.failed.store(true, Ordering::Release);
            return None;
        }
        Some(Self { commands, ended, signals, samples: 0 })
    }

    fn send(&self, message: Command) -> Option<()> {
        self.commands.try_send(message).ok()
    }
}

impl Drop for Wire {
    fn drop(&mut self) {
        // Cancellation bypasses queued microphone blocks.
        self.signals.stop.store(true, Ordering::Release);
    }
}

const POLL: Duration = Duration::from_millis(8);
const MESSAGE_LIMIT: usize = 1 << 20;

fn connect(endpoint: &Endpoint) -> Option<TcpStream> {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, endpoint.port));
    let stream = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).ok()?;
    stream.set_nodelay(true).ok()?;
    stream.set_write_timeout(Some(Duration::from_millis(250))).ok()?;
    stream.set_read_timeout(Some(POLL)).ok()?;
    Some(stream)
}

// RFC 6455 uses the system digest to authenticate the upgrade challenge.
fn accept(key: &str) -> String {
    unsafe extern "C" {
        fn CC_SHA1(data: *const u8, len: u32, digest: *mut u8) -> *mut u8;
    }
    const GUID: &str = "258eafa5-e914-47da-95ca-c5ab0dc85b11";
    let challenge = format!("{key}{}", GUID.to_ascii_uppercase());
    let mut digest = [0; 20];
    // SAFETY: CommonCrypto reads exactly this nonce and writes a 20-byte digest.
    unsafe { CC_SHA1(challenge.as_ptr(), challenge.len() as u32, digest.as_mut_ptr()); }
    base64(&digest)
}

fn upgrade(socket: &mut (impl Read + Write), endpoint: &Endpoint, stop: &AtomicBool) -> Option<Vec<u8>> {
    let mut nonce = [0; 16];
    crate::os_fs::random_bytes(&mut nonce)?;
    let key = base64(&nonce);
    let request = format!("GET /v1/realtime?model={} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\
        User-Agent: Cursio\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
        Sec-WebSocket-Version: 13\r\nSec-WebSocket-Key: {key}\r\n\r\n", endpoint.model, endpoint.port);
    socket.write_all(request.as_bytes()).ok()?;
    let mut bytes = Vec::new();
    let start = Instant::now();
    loop {
        if stop.load(Ordering::Acquire) || start.elapsed() > Duration::from_secs(3) { return None }
        receive(socket, &mut bytes)?;
        if let Some(at) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = std::str::from_utf8(&bytes[..at]).ok()?;
            let header = |name: &str| head.lines().filter_map(|line| line.split_once(':'))
                .find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.trim()).unwrap_or("");
            if head.split_whitespace().nth(1) != Some("101")
                || !header("upgrade").eq_ignore_ascii_case("websocket")
                || !header("connection").split(',').any(|v| v.trim().eq_ignore_ascii_case("upgrade"))
                || header("sec-websocket-accept") != accept(&key) { return None }
            return Some(bytes.split_off(at + 4));
        }
        if bytes.len() > 16384 { return None }
    }
}

fn receive(socket: &mut impl Read, bytes: &mut Vec<u8>) -> Option<()> {
    let mut block = [0; 16384];
    match socket.read(&mut block) {
        Ok(0) => return None,
        Ok(n) => bytes.extend_from_slice(&block[..n]),
        Err(e) if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::Interrupted) => {}
        Err(_) => return None,
    }
    (bytes.len() <= MESSAGE_LIMIT).then_some(())
}

fn frame(socket: &mut impl Write, opcode: u8, payload: &[u8]) -> Option<()> {
    let mut mask = [0; 4];
    crate::os_fs::random_bytes(&mut mask)?;
    socket.write_all(&ws::encode(opcode, payload, mask)).ok()
}

fn send(socket: &mut impl Write, event: Value) -> Option<()> {
    frame(socket, ws::TEXT, &serde_json::to_vec(&event).ok()?)
}

pub(super) trait Playback {
    fn play(&mut self, pcm: &[u8]) -> bool;
    fn drained(&self) -> Option<bool>;
}

fn exchange(mut socket: impl Read + Write, endpoint: &Endpoint, input: &Receiver<Command>,
    signals: &Signals, mut output: impl Playback) -> Option<()> {
    let stop = &signals.stop;
    let mut bytes = upgrade(&mut socket, endpoint, stop)?;
    let format = json!({"type":"audio/pcm", "rate":RATE});
    let mut session = json!({"type":"realtime", "output_modalities":["audio"], "audio":{
        "input":{"turn_detection":null, "format":format}, "output":{"format":format}
    }});
    if !endpoint.voice.is_empty() { session["audio"]["output"]["voice"] = json!(endpoint.voice); }
    send(&mut socket, json!({"type":"session.update", "session":session}))?;
    let mut deadline = Instant::now() + Duration::from_secs(5);
    let mut ready = false;
    let mut committed = false;
    let mut response: Option<String> = None;
    let mut done = false;
    let mut played = false;
    let mut fragment: Option<Vec<u8>> = None;
    loop {
        if stop.load(Ordering::Acquire) {
            // Dispose the queue before any potentially blocking socket write.
            drop(output);
            let mut cancel = json!({"type":"response.cancel"});
            if let Some(id) = response { cancel["response_id"] = json!(id); }
            let _ = send(&mut socket, if committed { cancel } else { json!({"type":"input_audio_buffer.clear"}) });
            return None;
        }
        if Instant::now() >= deadline { return None }
        if ready && !committed {
            match input.try_recv() {
                Ok(Command::Audio(pcm)) => {
                    for chunk in pcm.chunks(RATE / 20) {
                        if stop.load(Ordering::Acquire) { break }
                        let raw = chunk.iter().flat_map(|sample| sample.to_le_bytes()).collect::<Vec<_>>();
                        send(&mut socket, json!({"type":"input_audio_buffer.append", "audio":base64(&raw)}))?;
                    }
                }
                Ok(Command::Commit) => {
                    send(&mut socket, json!({"type":"input_audio_buffer.commit"}))?;
                    if stop.load(Ordering::Acquire) { continue }
                    send(&mut socket, json!({"type":"response.create"}))?;
                    committed = true;
                    deadline = Instant::now() + Duration::from_secs(30);
                }
                Err(TryRecvError::Disconnected) => return None,
                Err(TryRecvError::Empty) => {}
            }
        }
        let mut used = 0;
        while let Some((fin, opcode, body, len)) = ws::frame(&bytes[used..]).ok()? {
            if stop.load(Ordering::Acquire) { break }
            if bytes[used] & 0x70 != 0 || bytes[used + 1] & 0x80 != 0 { return None }
            used += len;
            match opcode {
                ws::TEXT if fragment.is_none() => fragment = Some(body),
                0 => fragment.as_mut()?.extend(body),
                9 if fin && body.len() <= 125 => { frame(&mut socket, ws::PONG, &body)?; continue }
                ws::PONG if fin && body.len() <= 125 => continue,
                _ => return None,
            }
            if fragment.as_ref()?.len() > MESSAGE_LIMIT { return None }
            if !fin { continue }
            let event: Value = serde_json::from_slice(&fragment.take()?).ok()?;
            match event["type"].as_str()? {
                "error" => return None,
                "session.updated" if !ready => {
                    let audio = &event["session"]["audio"];
                    if !audio["input"].get("turn_detection")?.is_null()
                        || (!endpoint.voice.is_empty() && audio["output"]["voice"] != endpoint.voice) { return None }
                    for side in ["input", "output"] {
                        let agreed = &audio[side]["format"];
                        if agreed["type"] != "audio/pcm" || agreed["rate"] != RATE { return None }
                    }
                    signals.ready.store(true, Ordering::Release);
                    if signals.check_only { return Some(()) }
                    ready = true;
                    deadline = Instant::now() + Duration::from_secs(70);
                }
                "response.created" if committed && response.is_none() => {
                    response = Some(event["response"]["id"].as_str()?.to_owned());
                }
                "response.output_audio.delta" | "response.audio.delta" => {
                    if done || response.as_ref()? != event["response_id"].as_str()? { continue }
                    let data = event["delta"].as_str()?;
                    let pcm = crate::term_images::decode_base64(data.as_bytes())?;
                    if pcm.is_empty() || base64(&pcm) != data { return None }
                    if stop.load(Ordering::Acquire) { break }
                    if !output.play(&pcm) { return None }
                    played = true;
                    deadline = Instant::now() + Duration::from_secs(30);
                }
                "response.done" => {
                    if done || response.as_ref()? != event["response"]["id"].as_str()? { continue }
                    if !played || event["response"]["status"] != "completed" { return None }
                    done = true;
                    deadline = Instant::now() + Duration::from_secs(70);
                }
                _ => {}
            }
        }
        bytes.drain(..used);
        if stop.load(Ordering::Acquire) { continue }
        if output.drained()? && done { return Some(()) }
        receive(&mut socket, &mut bytes)?;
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
        assert!(a.configure(6100, "small", "alto", true));
        assert!(!a.configure(6100, "small", "alto", true));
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
        assert!(a.configure(6100, "small", "bass", true));
        callback.push(44100., &[0.4; 160]);
        assert!(callback.finish().is_none());
        assert_eq!(second.finish().unwrap().len(), 100);
        assert!(a.configure(6100, "invalid?query", "", true));
        assert!(a.selected && a.endpoint.is_none());
        assert!(a.configure(0, "", "", true));
        assert!(!a.selected);
    }
}

#[cfg(test)]
mod loopback {
    use super::*;
    use super::super::{Agent, Binding, Call, Config, Effect, Facts, Input, Look, Machine, Notice, Pause, Phase};
    use crate::speech::Heard;

    #[derive(Clone, Copy, PartialEq)]
    enum Ending { Complete, Cut, Disconnect, WrongRate }

    #[derive(Default)]
    struct Recording {
        played: Vec<u8>,
        flushed: bool,
        events: Vec<Value>,
    }

    struct Output<'a> {
        record: &'a Mutex<Recording>,
        stop: &'a AtomicBool,
        ending: Ending,
    }

    impl Playback for Output<'_> {
        fn play(&mut self, pcm: &[u8]) -> bool {
            self.record.lock().unwrap().played.extend_from_slice(pcm);
            if self.ending == Ending::Cut { self.stop.store(true, Ordering::Release); }
            true
        }

        fn drained(&self) -> Option<bool> {
            Some(!self.record.lock().unwrap().played.is_empty())
        }
    }

    impl Drop for Output<'_> {
        fn drop(&mut self) { self.record.lock().unwrap().flushed = true; }
    }

    // Exercise the real upgrade, framing and event loop entirely in memory.
    struct Peer<'a> {
        record: &'a Mutex<Recording>,
        bytes: Vec<u8>,
        ending: Ending,
        reads: usize,
    }

    impl Peer<'_> {
        fn reply(&mut self, event: Value) {
            let body = serde_json::to_vec(&event).unwrap();
            self.bytes.push(0x81);
            if body.len() < 126 {
                self.bytes.push(body.len() as u8);
            } else {
                self.bytes.push(126);
                self.bytes.extend((body.len() as u16).to_be_bytes());
            }
            self.bytes.extend(body);
        }
    }

    impl Read for Peer<'_> {
        fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
            self.reads += 1;
            assert!(self.reads < 100);
            if self.bytes.is_empty() { return Err(ErrorKind::WouldBlock.into()) }
            let n = into.len().min(self.bytes.len()).min(67);
            into[..n].copy_from_slice(&self.bytes[..n]);
            self.bytes.drain(..n);
            Ok(n)
        }
    }

    impl Write for Peer<'_> {
        fn flush(&mut self) -> std::io::Result<()> { Ok(()) }

        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            if bytes.starts_with(b"GET ") {
                let request = std::str::from_utf8(bytes).unwrap();
                assert!(request.starts_with("GET /v1/realtime?model=group/local HTTP/1.1\r\nHost: 127.0.0.1:6100\r\n"));
                let key = request.lines().find_map(|s| s.strip_prefix("Sec-WebSocket-Key: ")).unwrap();
                self.bytes = format!("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n", accept(key)).into_bytes();
                return Ok(bytes.len());
            }
            let (true, ws::TEXT, body, len) = ws::frame(bytes).unwrap().unwrap() else { panic!() };
            assert_ne!(bytes[1] & 128, 0);
            let event: Value = serde_json::from_slice(&body).unwrap();
            match event["type"].as_str().unwrap() {
                "session.update" => {
                    let audio = &event["session"]["audio"];
                    assert_eq!(audio["output"]["voice"], "alto");
                    assert_eq!(audio["input"]["format"]["rate"], 24000);
                    assert_eq!(audio["input"]["turn_detection"], Value::Null);
                    let mut session = event["session"].clone();
                    if self.ending == Ending::WrongRate { session["audio"]["output"]["format"]["rate"] = json!(8000); }
                    self.reply(json!({"type":"session.updated", "session":session}));
                }
                "response.create" => {
                    self.reply(json!({"type":"response.created","response":{"id":"a"}}));
                    self.reply(json!({"type":"response.output_audio.delta","response_id":"old","delta":"AAAA"}));
                    self.reply(json!({"type":"response.output_audio.delta","response_id":"a","delta":"AQI="}));
                    if self.ending == Ending::Disconnect { self.bytes.extend([0x88, 0]); }
                    self.reply(json!({"type":"response.output_audio.delta","response_id":"a","delta":"AwQ="}));
                    self.reply(json!({"type":"response.done","response":{"id":"a","status":"completed"}}));
                }
                "response.cancel" => {
                    assert!(self.record.lock().unwrap().flushed);
                    assert_eq!(event["response_id"], "a");
                }
                _ => {}
            }
            self.record.lock().unwrap().events.push(event);
            Ok(len)
        }
    }

    fn lane() -> (Lane, Receiver<Command>, mpsc::Sender<bool>) {
        let mut lane = Lane::default();
        lane.configure(6100, "group/local", "alto", true);
        let (commands, input) = mpsc::sync_channel(8);
        let (result, ended) = mpsc::channel();
        lane.wire = Some(Wire { commands, ended, signals: Arc::default(), samples: 0 });
        (lane, input, result)
    }

    fn round_trip(ending: Ending) -> Recording {
        let (mut lane, input, _result) = lane();
        let call = Call::next();
        let tap = Tap::default();
        lane.attach(CaptureId::new(call, 1), tap.clone());
        tap.push(48_000., &[0.25; 4]);
        assert_eq!(lane.poll(), Ok(None));
        tap.push(48_000., &[-0.5; 2]);
        let id = SpeechId::new(call, 1);
        assert!(lane.commit(id).is_some());
        assert!(lane.commit(id).is_none());
        tap.push(48_000., &[1.; 20]);
        let record = Mutex::new(Recording::default());
        let signals = &lane.wire.as_ref().unwrap().signals;
        let stop = &signals.stop;
        let peer = Peer { record: &record, bytes: Vec::new(), ending, reads: 0 };
        let output = Output { record: &record, ending, stop };
        let complete = exchange(peer, lane.endpoint.as_ref().unwrap(), &input, signals, output);
        assert_eq!(complete.is_some(), ending == Ending::Complete);
        record.into_inner().unwrap()
    }

    #[test]
    fn settings_retry_stops_at_the_ack_even_with_audio_queued() {
        let (mut lane, input, _result) = lane();
        let tap = Tap::default();
        tap.push(24000., &[0.5; 8]);
        lane.attach(CaptureId::new(Call::next(), 1), tap);
        lane.drain(false).unwrap();
        let record = Mutex::new(Recording::default());
        let signals = Signals { check_only: true, ..Default::default() };
        let peer = Peer { record: &record, bytes: Vec::new(), ending: Ending::Complete, reads: 0 };
        let output = Output { record: &record, ending: Ending::Complete, stop: &signals.stop };
        assert!(exchange(peer, lane.endpoint.as_ref().unwrap(), &input, &signals, output).is_some());
        assert_eq!(record.lock().unwrap().events.len(), 1);
        assert!(matches!(input.try_recv(), Ok(Command::Audio(_))));
    }

    #[test]
    fn incompatible_audio_session_receives_no_microphone_data() {
        let record = round_trip(Ending::WrongRate);
        assert!(record.played.is_empty());
        assert_eq!(record.events.len(), 1);
        assert_eq!(record.events[0]["type"], "session.update");
    }

    #[test]
    fn streams_in_order_commits_once_and_renders_the_matching_reply() {
        let record = round_trip(Ending::Complete);
        let types: Vec<_> = record.events.iter().map(|e| e["type"].as_str().unwrap()).collect();
        assert_eq!(types, ["session.update", "input_audio_buffer.append", "input_audio_buffer.append",
            "input_audio_buffer.commit", "response.create"]);
        assert_eq!(record.events[1]["audio"], base64(&[0, 32, 0, 32]));
        assert_eq!(record.events[2]["audio"], base64(&[0, 192]));
        assert_eq!(record.played, [1, 2, 3, 4]);
    }

    #[test]
    fn cuts_flush_before_cancel_and_retire_the_remaining_audio() {
        let record = round_trip(Ending::Cut);
        assert_eq!(record.played, [1, 2]);
        assert_eq!(record.events.last().unwrap()["type"], "response.cancel");
    }

    #[test]
    fn a_close_frame_stops_playback_before_buffered_late_audio() {
        let record = round_trip(Ending::Disconnect);
        assert_eq!(record.played, [1, 2]);
        assert!(record.flushed);
    }

    fn call(now: Instant) -> Machine {
        let binding = Binding { thread: 7, host: String::new(), agent: Agent::Codex, account: String::new(), generation: 1 };
        let cfg = Config { hands_free: true, interrupt_by_voice: true, platform: super::super::Platform::Mac,
            proven: super::super::barge::BUILT_IN_CALL, ..Default::default() };
        let mut m = Machine::new(Call::next(), binding.clone(), cfg, now);
        m.conversation(0, "");
        m.step(Input::Look(Look { binding: Some(binding), facts: Facts::open() }), now);
        m
    }

    #[test]
    fn invalid_or_incomplete_selection_never_opens_a_thread_capture() {
        let now = Instant::now();
        for (port, model) in [(0, "local"), (6100, ""), (6100, "bad?key")] {
            let mut m = call(now);
            m.audio_target(&crate::config::VoiceConfig { realtime_port: port, realtime_model: model.into(), ..Default::default() });
            assert!(m.step(Input::Listen, now).is_empty());
            assert!(matches!(m.phase(), Phase::Paused(_)));
            assert!(matches!(m.snapshot(now).notice, Some(Notice::Failed(_))));
        }
    }

    #[test]
    fn recognizer_rollover_keeps_one_stream_and_barge_in_retires_its_worker() {
        use super::super::{Route, Sound, Processing};
        let now = Instant::now();
        let mut m = call(now);
        m.audio_target(&crate::config::VoiceConfig { realtime_port: 6100, realtime_model: "group/local".into(),
            realtime_voice: "alto".into(), ..Default::default() });
        let (audio, input, result) = lane();
        let signals = audio.wire.as_ref().unwrap().signals.clone();
        m.audio = audio;
        m.step(Input::Sound(Sound { route: Route::Speakers, processing: Processing::On, watch: true }), now);
        m.step(Input::Listen, now);
        let first = m.open_capture().unwrap();
        let tap = Tap::default();
        tap.push(24000., &[0.25]);
        m.audio.attach(first, tap);
        let at = now + Duration::from_secs(2);
        m.step(Input::Heard { capture: first, heard: Heard::Words("Which".into()) }, at);
        m.step(Input::Heard { capture: first, heard: Heard::Said("Which".into()) }, at);
        let second = m.open_capture().unwrap();
        assert_ne!(first, second);
        let tail = Tap::default();
        tail.push(24000., &[-0.5]);
        m.audio.attach(second, tail);
        let mut fx = m.step(Input::Heard { capture: second, heard: Heard::Said("file".into()) }, at);
        let end = at + Duration::from_secs(3);
        fx.extend(m.step(Input::Tick, end));
        let speech = fx.iter().find_map(|e| if let Effect::Realtime(id) = e { Some(*id) } else { None }).unwrap();
        m.audio.commit(speech).unwrap();
        assert!(matches!(input.try_recv(), Ok(Command::Audio(pcm)) if pcm == [8192]));
        assert!(matches!(input.try_recv(), Ok(Command::Audio(pcm)) if pcm == [-16384]));
        assert!(matches!(input.try_recv(), Ok(Command::Commit)));
        assert!(input.try_recv().is_err());
        let watch = m.watching().unwrap();
        let effects = m.step(Input::Interruption(watch), end);
        assert!(effects.contains(&Effect::Silence(speech)));
        assert!(signals.stop.load(Ordering::Acquire));
        assert!(result.send(true).is_err());
        assert!(m.open_capture().is_some_and(|id| id != second));
    }

    #[test]
    fn a_failed_reply_requires_retry_without_submitting_or_replaying_the_question() {
        let now = Instant::now();
        let mut m = call(now);
        m.audio_target(&crate::config::VoiceConfig { realtime_port: 6100, realtime_model: "group/local".into(),
            realtime_voice: "alto".into(), ..Default::default() });
        let (audio, _input, result) = lane();
        m.audio = audio;
        m.step(Input::Listen, now);
        let capture = m.open_capture().unwrap();
        let tap = Tap::default();
        tap.push(24_000., &[0.25; 24]);
        m.audio.attach(capture, tap);
        let mut effects = m.step(Input::Heard { capture, heard: Heard::Said("Explain this change".into()) }, now);
        let at = now + Duration::from_secs(3);
        effects.extend(m.step(Input::Tick, at));
        let speech = effects.iter().find_map(|fx| match fx { Effect::Realtime(id) => Some(*id), _ => None }).unwrap();
        m.audio.commit(speech).unwrap();
        result.send(false).unwrap();
        effects.extend(m.step(Input::Tick, at));
        assert_eq!(m.phase(), Phase::Paused(Pause::ReplyLost));
        assert!(matches!(m.snapshot(at).notice, Some(Notice::Failed(_))));
        effects.extend(m.step(Input::Tick, at + Duration::from_secs(60)));
        assert!(m.open_capture().is_none());
        effects.extend(m.step(Input::Resume, at + Duration::from_secs(61)));
        effects.extend(m.step(Input::Tick, at + Duration::from_secs(61)));
        assert!(m.open_capture().is_some_and(|id| id != capture));
        assert!(!effects.iter().any(|e| matches!(e, Effect::Submit { .. } | Effect::HandOver { .. } | Effect::Press { .. })));
    }
}
