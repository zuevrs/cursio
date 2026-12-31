//! Optional local voice for call replies. Piper gets one line on stdin and returns mono
//! PCM16 on stdout. Only the window owns the audio queue, so stopping never waits for a
//! process and a late chunk can never be heard in a different reply.
use super::{NoVoice, Pace, SpeechId, Spoke};
use super::super::pcm_out::Output;
use std::io::{Read, Write};
#[cfg(target_os = "macos")]
use std::io::ErrorKind;
#[cfg(target_os = "macos")]
use std::net::Shutdown;
#[cfg(target_os = "macos")]
use std::os::unix::net::UnixStream;
#[cfg(target_os = "macos")]
use std::os::unix::fs::PermissionsExt;
#[cfg(target_os = "macos")]
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

#[cfg(target_os = "macos")]
const PROFILE: &str = include_str!("piper/voice.sb");
const FIRST: Duration = Duration::from_secs(8);
const TOTAL: Duration = Duration::from_secs(25);

mod pcm;
#[cfg(windows)]
mod pc;
#[cfg(windows)]
use pc::{fenced, local_file, piper_program, pump};

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Source {
    binary: PathBuf,
    model: PathBuf,
}

impl Source {
    pub(super) fn from_paths(binary: &str, model: &str) -> Option<Self> {
        // A broken opt-in must not silently pick a different voice.
        (!binary.is_empty() || !model.is_empty()).then(|| Self { binary: binary.into(), model: model.into() })
    }

    #[cfg(all(test, target_os = "macos"))]
    fn command(&self, pace: Pace) -> Option<(Command, u32)> {
        self.command_for(pace, None).ok()
    }

    fn command_for(&self, pace: Pace, wanted: Option<&str>) -> Result<(Command, u32), Chunk> {
        if !piper_program(&self.binary) || !piper_model(&self.model) || !crate::speech::providers::packs::verified(&self.model) {
            return Err(Chunk::Missing);
        }
        let (rate, data) = model_info(&self.model.with_extension("onnx.json")).ok_or(Chunk::Missing)?;
        let code = data.get("language").and_then(|language| language.get("code")).map(|code| code.as_str().unwrap_or_default());
        crate::voice::reader::output::check_pack_language(code, wanted).map_err(Chunk::Refused)?;
        use crate::speech::providers::packs::runtime;
        if !runtime::verified(&self.binary, &crate::speech::local::cancel::Cancel::new()) { return Err(Chunk::Missing) }
        let mut command = fenced(&self.binary);
        #[cfg(target_os = "macos")]
        runtime::arguments(&self.binary, &mut command);
        command.arg("--model").arg(&self.model).arg("--output-raw");
        let length = match pace {
            Pace::Normal => None,
            Pace::Slow => Some("1.2"),
            Pace::Fast => Some("0.8"),
        };
        if let Some(scale) = length {
            command.args(["--length-scale", scale]);
        }
        Ok((command, rate))
    }

    /// Only a catalog selection can use another installed catalog language.
    /// Custom paths remain pinned to the exact pair the person selected.
    fn for_sentence(&self, wanted: Option<&str>) -> Self {
        let Some(language) = wanted.map(super::primary) else { return self.clone() };
        let Some(model) = crate::speech::providers::packs::for_language(&self.model, &language) else { return self.clone() };
        Self { binary: self.binary.clone(), model }
    }

    #[cfg(all(test, target_os = "macos"))]
    fn start(self, id: SpeechId, text: &str, pace: Pace) -> Result<Reply, NoVoice> {
        self.start_for(id, text, pace, "")
    }

    pub(super) fn start_for(self, id: SpeechId, text: &str, pace: Pace, hint: &str) -> Result<Reply, NoVoice> {
        Worker::default().start(self, id, text, pace, hint)
    }
}

struct Sentence {
    source: Source,
    wanted: Option<String>,
    pace: Pace,
    line: Vec<u8>,
    cancel: Arc<AtomicBool>,
    send: mpsc::SyncSender<Chunk>,
    start: Instant,
}

#[derive(Default)]
struct Worker {
    inbox: Option<mpsc::SyncSender<Sentence>>,
}

impl Worker {
    fn start(&mut self, source: Source, id: SpeechId, text: &str, pace: Pace, hint: &str) -> Result<Reply, NoVoice> {
        let line = line(text).ok_or_else(|| NoVoice::Failed(tr!("Try a shorter passage with Piper").to_string()))?;
        let cancel = Arc::new(AtomicBool::new(false));
        let (send, receive) = mpsc::sync_channel(256);
        let destination = super::destination::Destination::capture();
        let start = Instant::now();
        let mut job = Sentence { source, wanted: super::language_of(text, hint), pace, line, cancel: cancel.clone(), send, start };
        if let Some(inbox) = &self.inbox {
            match inbox.try_send(job) {
                Ok(()) => return Ok(Reply { id, destination, receive, cancel, start, began: None, output: None, done: false }),
                Err(mpsc::TrySendError::Disconnected(old) | mpsc::TrySendError::Full(old)) => job = old,
            }
        }
        // A replaced lookahead may still occupy the sole waiting slot.
        // Never block the UI while the cancelled worker exits.
        let (inbox, pending) = mpsc::sync_channel(1);
        std::thread::Builder::new().name("call-voice".into()).spawn(move || {
            let mut voice = Voice::default();
            voice.say(job);
            loop {
                match pending.recv_timeout(Duration::from_secs(12)) {
                    Ok(sentence) => voice.say(sentence),
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        voice = Voice::default();
                        let Ok(sentence) = pending.recv() else { return };
                        voice.say(sentence);
                    }
                }
            }
        }).map_err(|_| NoVoice::Failed(tr!("Check Piper and the audio output, then try again").to_string()))?;
        self.inbox = Some(inbox);
        Ok(Reply { id, destination, receive, cancel, start, began: None, output: None, done: false })
    }
}

#[derive(Default)]
struct Voice {
    #[cfg(target_os = "macos")]
    resident: Option<Resident>,
}

impl Voice {
    fn say(&mut self, sentence: Sentence) {
        let Sentence { source, wanted, pace, line, cancel, send, start } = sentence;
        if cancel.load(Ordering::Acquire) { return }
        let selected = source.for_sentence(wanted.as_deref());
        // Keep pack, runtime and language verification on every submission,
        // including cache hits. Only the pinned runtime has a framed stream.
        let (command, rate) = match selected.command_for(pace, wanted.as_deref()) {
            Ok(pair) => pair,
            Err(reason) => {
                *self = Self::default();
                let _ = send.try_send(reason);
                return
            }
        };
        let emit = |bytes: &[u8]| send.send(Chunk::Pcm(rate, bytes.to_vec())).is_ok();
        #[cfg(target_os = "macos")]
        let complete = self.synthesize(selected.resident(pace), command, line, &cancel, start, emit);
        #[cfg(windows)]
        let complete = pump(command, line, &cancel, start, emit);
        if complete { let _ = send.send(Chunk::End); }
    }
}

/// Only the foreground reply owns an output. A speculative sentence can
/// synthesize into its private bounded pipe but cannot open a device.
struct Prepared {
    text: String,
    hint: String,
    pace: Pace,
    reply: Reply,
}

struct Queue {
    other: Box<dyn super::Speaker>,
    worker: Worker,
    source: Option<Source>,
    active: Option<Reply>,
    ahead: Option<Prepared>,
    remaining: std::collections::VecDeque<String>,
    hint: String,
    pace: Pace,
    began: bool,
}

pub(super) fn queued(other: Box<dyn super::Speaker>) -> Box<dyn super::Speaker> {
    Box::new(Queue { other, worker: Worker::default(), source: None, active: None, ahead: None, remaining: Default::default(),
        hint: String::new(), pace: Pace::Normal, began: false })
}

impl Queue {
    fn clear(&mut self) {
        // Invalidate both generations before stopping the hardware. Neither
        // worker has a handle to the output, including across SpeechId reuse.
        if let Some(active) = &self.active { active.cancel.store(true, Ordering::Release); }
        if let Some(next) = &self.ahead { next.reply.cancel.store(true, Ordering::Release); }
        self.worker.inbox = None;
        self.ahead = None;
        self.active = None;
        self.remaining.clear();
    }

    fn advance(&mut self, id: SpeechId) -> Result<(), NoVoice> {
        let text = self.remaining.pop_front().ok_or(NoVoice::Unavailable)?;
        let ready = self.ahead.take().filter(|next| next.text == text && next.hint == self.hint && next.pace == self.pace);
        let reply = if let Some(mut next) = ready {
            // The producer has its own deadline. Time spent waiting for the
            // previous sentence to drain is not a stalled audio destination.
            next.reply.start = Instant::now();
            next.reply.id = id;
            next.reply
        } else {
            self.worker.start(self.source.clone().ok_or(NoVoice::Unavailable)?, id, &text, self.pace, &self.hint)?
        };
        self.active = Some(reply);
        Ok(())
    }

    fn prepare_one(&mut self, id: SpeechId, text: &str, hint: &str) {
        let Some(source) = self.source.clone() else { return };
        if !self.active.as_ref().is_some_and(|active| active.id == id && active.output.is_some()) { return }
        if self.ahead.as_ref().is_some_and(|next| next.text == text && next.hint == hint) { return }
        self.ahead = None;
        if let Ok(reply) = self.worker.start(source, id, text, self.pace, hint) {
            self.ahead = Some(Prepared { text: text.into(), hint: hint.into(), pace: self.pace, reply });
        }
    }
}

impl super::Speaker for Queue {
    fn local_service(&self) -> bool { self.other.local_service() }

    fn call_voice(&mut self, config: &crate::config::VoiceConfig) {
        let source = if config.speech_service_enabled || config.piper_disabled { None } else {
            Source::from_paths(&config.piper_binary, &crate::speech::providers::packs::selected(&config.piper_model))
        };
        if self.source != source { self.clear(); self.source = source; }
        self.other.call_voice(config);
    }

    fn prepare(&mut self) { self.clear(); self.other.prepare(); }
    fn prepare_preview(&mut self, voices: &[super::Voice]) { self.clear(); self.other.prepare_preview(voices); }

    fn speak(&mut self, id: SpeechId, text: &str, hint: &str) -> Result<(), NoVoice> {
        if self.source.is_none() { return self.other.speak(id, text, hint) }
        if self.active.is_some() { self.clear(); }
        self.began = false;
        self.pace = super::preferences().pace;
        hint.clone_into(&mut self.hint);
        self.remaining = super::sentences(text).map(str::to_owned).collect();
        self.advance(id)
    }

    fn prefetch(&mut self, id: SpeechId, text: &str, hint: &str) {
        if self.remaining.is_empty() { self.prepare_one(id, text, hint); }
    }

    fn discard_prefetch(&mut self) {
        if self.remaining.is_empty() { self.ahead = None; }
    }

    fn stop(&mut self, id: SpeechId) {
        if self.active.as_ref().is_some_and(|a| a.id == id) || self.ahead.as_ref().is_some_and(|a| a.reply.id == id) {
            self.clear();
        }
        self.other.stop(id);
    }

    fn stop_with_progress(&mut self, id: SpeechId) -> Option<(u64, u32)> {
        if let Some(active) = self.active.as_mut().filter(|a| a.id == id) {
            active.cancel.store(true, Ordering::Release);
            self.ahead = None;
            let position = active.stop_with_progress();
            self.clear();
            return position;
        }
        self.other.stop_with_progress(id)
    }

    fn poll(&mut self) -> Vec<(SpeechId, Spoke)> {
        let Some(reply) = &mut self.active else { return self.other.poll() };
        if self.other.audible() { return Vec::new() }
        let id = reply.id;
        let Some(how) = reply.poll() else {
            if self.ahead.is_none() && let Some(next) = self.remaining.front().cloned() {
                self.prepare_one(id, &next, &self.hint.clone());
            }
            return Vec::new();
        };
        self.active = None;
        if how != Spoke::Finished { self.clear(); }
        if self.remaining.is_empty() { return vec![(id, how)] }
        if let Err(why) = self.advance(id) {
            self.clear();
            return vec![(id, Spoke::Failed(why))];
        }
        Vec::new()
    }

    fn began(&mut self) -> Vec<(SpeechId, Instant)> {
        let Some(reply) = &mut self.active else { return self.other.began() };
        if !self.began && let Some(at) = reply.began.take() {
            self.began = true;
            return vec![(reply.id, at)];
        }
        Vec::new()
    }

    fn busy(&self) -> bool { self.active.is_some() || self.other.busy() }
    fn audible(&self) -> bool { self.active.is_some() || self.other.audible() }
}

fn line(text: &str) -> Option<Vec<u8>> {
    if text.len() > 8192 || text.trim().is_empty() || text.contains('\0') { return None; }
    let mut line = text.trim().replace(['\r', '\n'], " ").into_bytes();
    line.push(b'\n');
    Some(line)
}

#[cfg(target_os = "macos")]
fn local_file(path: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt as _;
    if !path.is_absolute() || crate::os_fs::is_far(path) || !path.is_file() { return false; }
    let Ok(name) = std::ffi::CString::new(path.as_os_str().as_bytes()) else { return false };
    // SAFETY: name is NUL terminated. statfs writes this plain record during the call.
    let mut stat: libc::statfs = unsafe { std::mem::zeroed() };
    unsafe { libc::statfs(name.as_ptr(), &mut stat) == 0 && stat.f_flags & libc::MNT_LOCAL as u32 != 0 }
}

#[cfg(target_os = "macos")]
pub(crate) fn piper_program(path: &Path) -> bool {
    local_file(path) && path.metadata().is_ok_and(|info| info.permissions().mode() & 0o111 != 0)
}

pub(crate) fn piper_model(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext == "onnx") && local_file(path) && path.metadata().is_ok_and(|info| info.len() > 0)
}

#[cfg(target_os = "macos")]
pub(crate) fn sample_rate(path: &Path) -> Option<u32> {
    model_info(path).map(|(rate, _)| rate)
}

fn model_info(path: &Path) -> Option<(u32, serde_json::Value)> {
    if !local_file(path) || path.metadata().ok()?.len() > 1_048_576 { return None; }
    let file = std::fs::File::open(path).ok()?;
    let data: serde_json::Value = serde_json::from_reader(std::io::BufReader::new(file.take(1_048_576))).ok()?;
    let rate = u32::try_from(data["audio"]["sample_rate"].as_u64()?).ok()?;
    (8_000..=48_000).contains(&rate).then_some((rate, data))
}

#[cfg(target_os = "macos")]
fn fenced(binary: &Path) -> Command {
    let mut command = Command::new(crate::fence::SANDBOX_EXEC);
    command.args(["-p", PROFILE]).arg(binary).env_clear().current_dir("/")
        .env("PATH", "/usr/bin:/bin").env("LANG", "en_US.UTF-8").env("PYTHONDONTWRITEBYTECODE", "1")
        .stderr(Stdio::null());
    command
}

// Raw Piper stdout has no sentence delimiter. Only the verified private
// Python runtime can supply one without writing speech to disk. A length
// of zero ends exactly one request, including its final silence.
#[cfg(target_os = "macos")]
const STREAM: &str = r#"
import struct, sys
sys.path.insert(0, sys.argv[1])
from piper_tts import PiperVoice, SynthesisConfig
voice = PiperVoice.load(sys.argv[2])
config = SynthesisConfig(length_scale=float(sys.argv[3]) if sys.argv[3] else None)
out = sys.stdout.buffer
for line in sys.stdin.buffer:
    for chunk in voice.synthesize(line.decode('utf-8').rstrip('\n'), syn_config=config):
        data = chunk.audio_int16_bytes
        if data:
            out.write(struct.pack('>I', len(data)))
            out.write(data)
            out.flush()
    out.write(bytes(4))
    out.flush()
"#;

#[cfg(target_os = "macos")]
#[derive(PartialEq, Eq)]
struct VoiceKey {
    source: Source,
    pace: Pace,
    files: [(u64, u64, i64, i64); 3],
}

#[cfg(target_os = "macos")]
impl Source {
    fn resident(&self, pace: Pace) -> Option<(VoiceKey, Command)> {
        use std::os::unix::fs::MetadataExt;
        // The installer adds its private module path only for the pinned
        // interpreter. Never pass Python source to a custom executable.
        let mut runtime = Command::new(&self.binary);
        crate::speech::providers::packs::runtime::arguments(&self.binary, &mut runtime);
        let root = runtime.get_args().last()?;
        let stamp = |path: &Path| {
            let m = path.metadata().ok()?;
            Some((m.dev(), m.ino(), m.ctime(), m.ctime_nsec()))
        };
        let files = [stamp(&self.binary)?, stamp(&self.model)?, stamp(&self.model.with_extension("onnx.json"))?];
        let mut command = fenced(&self.binary);
        command.args(["-I", "-S", "-B", "-c", STREAM]).arg(root).arg(&self.model)
            .arg(match pace { Pace::Slow => "1.2", Pace::Normal => "", Pace::Fast => "0.8" });
        Some((VoiceKey { source: self.clone(), pace, files }, command))
    }
}

#[cfg(target_os = "macos")]
struct Resident {
    key: VoiceKey,
    child: std::process::Child,
    pipe: UnixStream,
}

#[cfg(target_os = "macos")]
impl Drop for Resident {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(target_os = "macos")]
impl Resident {
    fn launch(key: VoiceKey, mut command: Command) -> Option<Self> {
        let (pipe, other) = UnixStream::pair().ok()?;
        let tick = Some(Duration::from_millis(8));
        pipe.set_read_timeout(tick).ok()?;
        pipe.set_write_timeout(tick).ok()?;
        let child = command.stdin(OwnedFd::from(other.try_clone().ok()?)).stdout(OwnedFd::from(other)).spawn().ok()?;
        Some(Self { key, child, pipe })
    }

    fn stream(&mut self, line: &[u8], cancel: &AtomicBool, start: Instant, mut send: impl FnMut(&[u8]) -> bool) -> bool {
        if !matches!(self.child.try_wait(), Ok(None)) { return false }
        let current = |started| !cancel.load(Ordering::Acquire) && start.elapsed() < if started { TOTAL } else { FIRST };
        // One bounded line fits in a fresh local socket. A partial write
        // retires the stream so its prefix cannot reach a later request.
        if !current(false) || self.pipe.write_all(line).is_err() { return false }
        let mut read = |mut dst: &mut [u8], started| {
            while !dst.is_empty() && current(started) {
                match self.pipe.read(dst) {
                    Ok(0) => return false,
                    Ok(n) => dst = &mut dst[n..],
                    Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => {}
                    Err(_) => return false,
                }
            }
            dst.is_empty() && current(started)
        };
        let mut frames = pcm::Frames::default();
        let mut buffer = [0; 12_288];
        let mut budget = 2_880_000;
        loop {
            let mut size = [0; 4];
            if !read(&mut size, frames.started()) { return false }
            let mut left = u32::from_be_bytes(size) as usize;
            if left == 0 { return frames.complete() }
            if left > budget || left % 2 != 0 { return false }
            budget -= left;
            while left != 0 {
                let offset = frames.prefix(&mut buffer);
                let n = left.min(buffer.len() - offset);
                if !read(&mut buffer[offset..offset+n], frames.started())
                    || !frames.push(&buffer[..offset+n], &mut send) { return false }
                left -= n;
            }
        }
    }
}

#[cfg(target_os = "macos")]
impl Voice {
    fn synthesize(&mut self, warm: Option<(VoiceKey, Command)>, once: Command, line: Vec<u8>,
        cancel: &AtomicBool, start: Instant, mut send: impl FnMut(&[u8]) -> bool) -> bool {
        if cancel.load(Ordering::Acquire) || start.elapsed() >= FIRST { return false }
        if let Some((key, command)) = warm {
            if self.resident.as_ref().is_none_or(|voice| voice.key != key) {
                self.resident = None;
                self.resident = Resident::launch(key, command);
            }
            let mut delivered = false;
            if let Some(voice) = &mut self.resident {
                if voice.stream(&line, cancel, start, |bytes| {
                    delivered = true;
                    send(bytes)
                }) { return true }
                self.resident = None;
                // A failed/abandoned sentence must never be heard twice.
                if delivered { return false }
            }
        } else {
            self.resident = None;
        }
        pump(once, line, cancel, start, send)
    }
}

// A private socket pair gives us nonblocking reads and writes even when a child stops
// taking input or never closes stdout. No listener or address is opened.
#[cfg(target_os = "macos")]
fn pump(mut command: Command, line: Vec<u8>, cancel: &AtomicBool, start: Instant, mut send: impl FnMut(&[u8]) -> bool) -> bool {
    if cancel.load(Ordering::Acquire) || start.elapsed() >= FIRST { return false; }
    let Ok((mut pipe, other)) = UnixStream::pair() else { return false };
    let Ok(input) = other.try_clone() else { return false };
    if pipe.set_nonblocking(true).is_err() { return false; }
    command.stdin(OwnedFd::from(input)).stdout(OwnedFd::from(other));
    let Ok(mut child) = command.spawn() else { return false };
    drop(command);
    let mut left = line.as_slice();
    // Reserve space to rejoin a sample split across reads without queuing a
    // separate two-byte audio buffer. Keep each emission within one output block.
    let mut buffer = [0; 12_288];
    let mut total = 0;
    let mut ended = false;
    let mut frames = pcm::Frames::default();
    loop {
        if cancel.load(Ordering::Acquire) || start.elapsed() >= TOTAL || !frames.started() && start.elapsed() >= FIRST {
            break;
        }
        if !left.is_empty() {
            match pipe.write(left) {
                Ok(0) => break,
                Ok(n) => {
                    left = &left[n..];
                    if left.is_empty() && pipe.shutdown(Shutdown::Write).is_err() { break; }
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock => {}
                Err(_) => break,
            }
        }
        if !ended {
            let offset = frames.prefix(&mut buffer);
            match pipe.read(&mut buffer[offset..]) {
                Ok(0) => ended = true,
                Ok(n) => {
                    total += n;
                    if total > 2_880_000 || !frames.push(&buffer[..offset + n], &mut send) { break; }
                    continue;
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock => {}
                Err(_) => break,
            }
        }
        if ended {
            match child.try_wait() {
                Ok(Some(status)) => return status.success() && frames.complete() && left.is_empty(),
                Ok(None) => {}
                Err(_) => break,
            }
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    let _ = child.kill();
    let _ = child.wait();
    false
}

enum Chunk {
    Refused(NoVoice),
    Missing,
    Pcm(u32, Vec<u8>),
    End,
}

pub(super) struct Reply {
    destination: super::destination::Destination,
    pub(super) id: SpeechId,
    pub(super) began: Option<Instant>,
    receive: Receiver<Chunk>,
    cancel: Arc<AtomicBool>,
    start: Instant,
    output: Option<Output>,
    done: bool,
}

impl Reply {
    pub(super) fn stop_with_progress(&mut self) -> Option<(u64, u32)> {
        self.output.take().and_then(Output::stop_with_progress)
    }

    pub(super) fn poll(&mut self) -> Option<Spoke> {
        let failed = || Some(Spoke::Failed(NoVoice::Failed(
            tr!("Check Piper and the audio output, then try again").to_string()
        )));
        if self.cancel.load(Ordering::Acquire) || self.destination.changed() { return Some(Spoke::Cut); }
        #[cfg(target_os = "macos")]
        if self.output.as_ref().is_some_and(Output::stalled) { return failed(); }
        while !self.done {
            let limit = if self.output.is_none() { FIRST } else { TOTAL };
            if self.start.elapsed() >= limit { return failed(); }
            if let Some(output) = &self.output {
                output.busy();
                if output.failed() { return failed() }
                if !output.has_room() { return None }
            }
            match self.receive.try_recv() {
                Ok(Chunk::Pcm(rate, bytes)) => {
                    let first = self.output.is_none();
                    if first {
                        self.output = Output::at_rate(rate);
                        if self.destination.changed() { return Some(Spoke::Cut); }
                    }
                    let Some(output) = &mut self.output else { return failed() };
                    if !output.push(&bytes) { return failed(); }
                    if first { self.began = Some(Instant::now()); }
                }
                Ok(Chunk::Refused(no)) => return Some(Spoke::Failed(no)),
                Ok(Chunk::Missing) => return Some(Spoke::Failed(NoVoice::Failed(
                    tr!("Check the Piper executable, .onnx model and .onnx.json file, then try again").to_string()
                ))),
                Ok(Chunk::End) => self.done = true,
                Err(TryRecvError::Disconnected) if self.output.is_none() => return Some(Spoke::Failed(NoVoice::Failed(
                    tr!("Piper returned no usable speech. Check the model, retry or select System in Dictation").to_string()
                ))),
                Err(TryRecvError::Disconnected) => return failed(),
                Err(TryRecvError::Empty) => return None,
            }
        }
        let Some(output) = &self.output else { return failed() };
        if output.busy() { None } else if output.failed() { failed() } else { Some(Spoke::Finished) }
    }
}

impl Drop for Reply {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
    }
}

#[cfg(target_os = "macos")]
#[cfg(test)]
mod warm_tests {
    use super::*;

    fn fake(script: &str, pace: Pace) -> (VoiceKey, Command) {
        let mut command = fenced(Path::new("/bin/sh"));
        command.args(["-c", script]);
        (VoiceKey { source: Source { binary: "/bin/sh".into(), model: "fake.onnx".into() },
            pace, files: [(0, 0, 0, 0); 3] }, command)
    }

    #[test]
    fn consecutive_sentences_share_one_child_and_a_new_pace_replaces_it() {
        let mut voice = Voice::default();
        let mut heard = Vec::new();
        let script = r#"while IFS= read -r line; do
            printf '\000\000\000\004%s\000\000\000\000' "$line"
        done"#;
        let mut child = None;
        for (text, pace) in [("abcd", Pace::Normal), ("efgh", Pace::Normal), ("ijkl", Pace::Fast)] {
            assert!(voice.synthesize(Some(fake(script, pace)), fenced(Path::new("/usr/bin/false")),
                line(text).unwrap(), &AtomicBool::new(false), Instant::now(), |part| {
                    heard.extend_from_slice(part);
                    true
                }));
            let id = voice.resident.as_ref().unwrap().child.id();
            if let Some(previous) = child { assert_eq!(previous == id, pace == Pace::Normal); }
            child = Some(id);
        }
        assert_eq!(heard, b"abcdefghijkl");
    }

    #[test]
    fn a_dead_child_falls_back_only_before_the_first_sample_and_a_cut_reaps_it() {
        let mut voice = Voice::default();
        let mut heard = Vec::new();
        for (script, cut, ok) in [
            ("exit 1", false, true),
            (r#"read -r line; printf '\000\000\000\004abcd'; exit 1"#, false, false),
            (r#"read -r line; printf '\000\000\000\004efgh'; while :; do :; done"#, true, false),
        ] {
            let cancel = AtomicBool::new(false);
            let start = Instant::now();
            let result = voice.synthesize(Some(fake(script, Pace::Normal)), fenced(Path::new("/bin/cat")),
                line("one").unwrap(), &cancel, start, |part| {
                    heard.extend_from_slice(part);
                    cancel.store(cut, Ordering::Release);
                    true
                });
            assert_eq!(result, ok);
            assert!(start.elapsed() < crate::testkit::slack_for(Duration::from_secs(3)));
            assert!(voice.resident.is_none());
        }
        assert_eq!(heard, b"one\nabcdefgh");
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests;

#[cfg(all(test, target_os = "macos"))]
mod delayed;

#[cfg(all(test, target_os = "macos"))]
#[path = "../../sample/invocation_tests.rs"]
mod invocation_tests;
