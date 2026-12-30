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
        let wanted = super::language_of(text, hint);
        let line = line(text).ok_or_else(|| NoVoice::Failed(
            tr!("Try a shorter passage with Piper").to_string()
        ))?;
        let cancel = Arc::new(AtomicBool::new(false));
        let stopped = cancel.clone();
        let (send, receive) = mpsc::sync_channel(256);
        let destination = super::destination::Destination::capture();
        let start = Instant::now();
        std::thread::Builder::new().name("call-voice".into()).spawn(move || {
            if stopped.load(Ordering::Acquire) { return; }
            let selected = self.for_sentence(wanted.as_deref());
            let (command, rate) = match selected.command_for(pace, wanted.as_deref()) {
                Ok(pair) => pair,
                Err(reason) => {
                    let _ = send.try_send(reason);
                    return;
                }
            };
            let complete = pump(command, line, &stopped, start, |bytes| {
                send.send(Chunk::Pcm(rate, bytes.to_vec())).is_ok()
            });
            if complete {
                let _ = send.send(Chunk::End);
            }
        }).map_err(|_| NoVoice::Failed(tr!("Check Piper and the audio output, then try again").to_string()))?;
        Ok(Reply { id, destination, receive, cancel, start, began: None, output: None, done: false })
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
    source: Option<Source>,
    active: Option<Reply>,
    ahead: Option<Prepared>,
    remaining: std::collections::VecDeque<String>,
    hint: String,
    pace: Pace,
    began: bool,
}

pub(super) fn queued(other: Box<dyn super::Speaker>) -> Box<dyn super::Speaker> {
    Box::new(Queue { other, source: None, active: None, ahead: None, remaining: Default::default(),
        hint: String::new(), pace: Pace::Normal, began: false })
}

impl Queue {
    fn clear(&mut self) {
        // Invalidate both generations before stopping the hardware. Neither
        // worker has a handle to the output, including across SpeechId reuse.
        if let Some(active) = &self.active { active.cancel.store(true, Ordering::Release); }
        if let Some(next) = &self.ahead { next.reply.cancel.store(true, Ordering::Release); }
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
            self.source.clone().ok_or(NoVoice::Unavailable)?.start_for(id, &text, self.pace, &self.hint)?
        };
        self.active = Some(reply);
        Ok(())
    }

    fn prepare_one(&mut self, id: SpeechId, text: &str, hint: &str) {
        let Some(source) = self.source.clone() else { return };
        if !self.active.as_ref().is_some_and(|active| active.id == id && active.output.is_some()) { return }
        if self.ahead.as_ref().is_some_and(|next| next.text == text && next.hint == hint) { return }
        self.ahead = None;
        if let Ok(reply) = source.start_for(id, text, self.pace, hint) {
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

#[cfg(all(test, target_os = "macos"))]
mod tests;

#[cfg(all(test, target_os = "macos"))]
mod delayed;

#[cfg(all(test, target_os = "macos"))]
#[path = "../../sample/invocation_tests.rs"]
mod invocation_tests;
