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
            let (command, rate) = match self.command_for(pace, wanted.as_deref()) {
                Ok(pair) => pair,
                Err(reason) => {
                    let _ = send.try_send(reason);
                    return;
                }
            };
            let complete = pump(command, line, &stopped, start, |bytes| {
                send.try_send(Chunk::Pcm(rate, bytes.to_vec())).is_ok()
            });
            if complete {
                let _ = send.try_send(Chunk::End);
            }
        }).map_err(|_| NoVoice::Failed(tr!("Check Piper and the audio output, then try again").to_string()))?;
        Ok(Reply { id, destination, receive, cancel, start, began: None, output: None, done: false })
    }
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
        if self.destination.changed() { return Some(Spoke::Cut); }
        #[cfg(target_os = "macos")]
        if self.output.as_ref().is_some_and(Output::stalled) { return failed(); }
        while !self.done {
            let limit = if self.output.is_none() { FIRST } else { TOTAL };
            if self.start.elapsed() >= limit { return failed(); }
            #[cfg(windows)]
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
