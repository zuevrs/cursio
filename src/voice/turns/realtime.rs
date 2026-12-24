//! An optional local Realtime endpoint. Every request owns one socket. A completed
//! question can send its own PCM only. Tools, control messages, account credentials,
//! Thread history and voice captured in other panes never enter the connection.
use super::{CaptureId, SpeechId, loopback::Link, pcm_out::Output, Spoke, NoVoice};
use serde_json::{Value, json};
use std::net::{Shutdown, TcpStream};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

const RATE: usize = 24000;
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
        }
    }

    fn finish(self) -> Option<Vec<i16>> {
        let mut s = self.0.lock().ok()?;
        if s.invalid { return None }
        s.invalid = true;
        Some(std::mem::take(&mut s.data))
    }
}

#[derive(Clone)]
pub(super) struct Endpoint {
    port: u16,
    model: String,
    voice: String,
}

impl Endpoint {
    pub(super) fn new(port: u16, model: &str, voice: &str) -> Option<Self> {
        let valid = |s: &str| s.len() <= 128 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b));
        (port != 0 && !model.is_empty() && valid(model) && valid(voice))
            .then(|| Self { port, model: model.into(), voice: voice.into() })
    }
}

#[derive(Default)]
pub(super) struct Lane {
    pub endpoint: Option<Endpoint>,
    pub capture: Option<(CaptureId, Tap)>,
    pub watch: Option<(CaptureId, Tap)>,
    pub pending: Option<Reply>,
    pub unverified: Option<CaptureId>,
    pub ready: Option<(SpeechId, Reply)>,
}

enum Packet { Audio(Vec<u8>), Done(String) }

#[derive(Default)]
struct Active {
    canceled: bool,
    socket: Option<TcpStream>,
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
            if let Some(socket) = a.socket.take() { let _ = socket.shutdown(Shutdown::Both); }
        }
    }
}

impl Reply {
    pub(super) fn start(endpoint: Endpoint, question: &str, tap: Option<Tap>, previous: Option<(String, String)>) -> Self {
        let (send, events) = mpsc::sync_channel(96);
        let active = Arc::new(Mutex::new(Active::default()));
        let worker = active.clone();
        let until = Instant::now() + Duration::from_secs(15);
        let _ = std::thread::Builder::new().name("voice-audio".into()).spawn(move || {
            if let Some(samples) = tap.and_then(Tap::finish) {
                let _ = exchange(endpoint, samples, previous, worker, until, send);
            }
        });
        Self { question: question.into(), active, events, first: None, until }
    }

    pub(super) fn ready(&mut self) -> Option<bool> {
        if Instant::now() >= self.until { return Some(false) }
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
    let end = (samples.iter().rposition(audible)? + RATE / 4).min(samples.len());
    if end - start < RATE / 10 || active.lock().ok()?.canceled { return None }
    let mut link = Link::connect(endpoint.port, &endpoint.model, until)?;
    {
        let mut a = active.lock().ok()?;
        if a.canceled { return None }
        a.socket = Some(link.socket()?);
    }
    if link.read()?["type"] != "session.created" { return None }
    let fmt = json!({"type":"audio/pcm","rate":RATE});
    let mut output = json!({"format":fmt});
    if !endpoint.voice.is_empty() { output["voice"] = Value::String(endpoint.voice) }
    link.send(&json!({"type":"session.update","session":{
        "type":"realtime","output_modalities":["audio"],"instructions":include_str!("machine/conversation/question.txt").trim(),
        "audio":{"input":{"format":fmt,"turn_detection":null},"output":output},"tools":[],"tool_choice":"none"
    }}))?;
    let ack = link.read()?;
    if ack["type"] != "session.updated" || !ack.pointer("/session/audio/input/turn_detection")?.is_null()
        || !ack["session"]["tools"].as_array()?.is_empty() { return None }
    for key in ["input", "output"] {
        let f = &ack["session"]["audio"][key]["format"];
        if f["type"] != "audio/pcm" || f["rate"] != RATE { return None }
    }
    if let Some((q, a)) = previous {
        for (role, kind, text) in [("user","input_text",q), ("assistant","output_text",a)] {
            link.send(&json!({"type":"conversation.item.create","item":{"type":"message","role":role,
                "content":[{"type":kind,"text":text}]}}))?;
        }
    }
    for block in samples[start..end].chunks(RATE / 5) {
        let bytes: Vec<_> = block.iter().flat_map(|x| x.to_le_bytes()).collect();
        link.send(&json!({"type":"input_audio_buffer.append","audio":crate::mcp::base64(&bytes)}))?;
    }
    link.send(&json!({"type":"input_audio_buffer.commit"}))?;
    link.send(&json!({"type":"response.create"}))?;
    let mut response = None;
    let mut total = 0;
    let mut transcript = String::new();
    for _ in 0..2048 {
        let event = link.read()?;
        match event["type"].as_str()? {
            "response.created" if response.is_none() => response = Some(event["response"]["id"].as_str()?.to_owned()),
            "response.output_audio.delta" | "response.output_audio_transcript.done" => {
                if event["response_id"].as_str()? != response.as_deref()? { return None }
                if let Some(words) = event["transcript"].as_str() {
                    transcript = super::clean::speakable(words, 360).text;
                    continue
                }
                let data = crate::browser::unbase64(event["delta"].as_str()?)?;
                total += data.len();
                if data.is_empty() || total > RATE * 2 * 15 { return None }
                send.send(Packet::Audio(data)).ok()?;
            }
            "response.done" => {
                let r = &event["response"];
                if total == 0 || total % 2 != 0 || r["id"].as_str()? != response.as_deref()? || r["status"] != "completed" { return None }
                return send.send(Packet::Done(transcript)).ok()
            }
            "error" | "response.function_call_arguments.delta" | "response.created" => return None,
            _ => {}
        }
    }
    None
}

pub(super) struct Playing {
    pub id: SpeechId,
    reply: Reply,
    player: Output,
    done: Option<String>,
}

impl Playing {
    pub fn start(id: SpeechId, mut reply: Reply) -> Option<Self> {
        let mut player = Output::new()?;
        if !player.push(&reply.first.take()?) { return None }
        Some(Self { id, reply, player, done: None })
    }

    pub fn poll(&mut self) -> Option<(Spoke, Option<(String, String)>)> {
        let failed = || Some((Spoke::Failed(NoVoice::Unavailable), None));
        if self.done.is_none() {
            for _ in 0..16 {
                match self.reply.events.try_recv() {
                    Ok(Packet::Audio(data)) => if !self.player.push(&data) { return failed() },
                    Ok(Packet::Done(text)) => { self.done = Some(text); break }
                    Err(mpsc::TryRecvError::Empty) if Instant::now() < self.reply.until => return None,
                    _ => return failed(),
                }
            }
        }
        if self.player.busy() { return None }
        if self.player.failed() { return failed() }
        let text = self.done.take()?;
        Some((Spoke::Finished, (!text.is_empty()).then(|| (self.reply.question.clone(), text))))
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
    fn disabled_by_default_and_rejects_addresses_or_query_parameters() {
        assert!(Endpoint::new(0, "test", "one").is_none());
        assert!(Endpoint::new(5000, "foo&key=bar", "").is_none());
        assert!(Endpoint::new(5000, "test", "https://example.org").is_none());
        assert!(Endpoint::new(5000, "test", "").is_some());
    }

    #[test]
    fn canceled_questions_close_their_own_transport() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let socket = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut client, _) = listener.accept().unwrap();
        client.set_read_timeout(Some(crate::testkit::slack_for(Duration::from_secs(1)))).unwrap();
        let active = Arc::new(Mutex::new(Active { canceled: false, socket: Some(socket) }));
        let (_, events) = mpsc::channel();
        drop(Reply { question: String::new(), active: active.clone(), events, until: Instant::now(), first: None });
        assert!(active.lock().unwrap().canceled);
        assert_eq!(std::io::Read::read(&mut client, &mut [0u8]).unwrap(), 0);
    }
}
