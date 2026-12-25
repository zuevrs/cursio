//! Optional local voice for call replies. Piper gets one line on stdin and returns mono
//! PCM16 on stdout. Only the window owns the audio queue, so stopping never waits for a
//! process and a late chunk can never be heard in a different reply.
use super::{NoVoice, Pace, SpeechId, Spoke};
use super::super::pcm_out::Output;
use std::io::{ErrorKind, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::os::unix::fs::PermissionsExt;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

const PROFILE: &str = include_str!("piper/voice.sb");
const FIRST: Duration = Duration::from_secs(8);
const TOTAL: Duration = Duration::from_secs(25);

#[derive(Clone)]
pub(super) struct Source {
    binary: PathBuf,
    model: PathBuf,
}

impl Source {
    pub(super) fn from_paths(binary: &str, model: &str) -> Option<Self> {
        // A broken opt-in must not silently pick a different voice.
        (!binary.is_empty() || !model.is_empty()).then(|| Self { binary: binary.into(), model: model.into() })
    }

    fn command(&self, pace: Pace) -> Option<(Command, u32)> {
        if !local_file(&self.binary)
            || self.binary.metadata().ok()?.permissions().mode() & 0o111 == 0
            || self.model.extension()? != "onnx" || !local_file(&self.model)
        {
            return None;
        }
        let rate = sample_rate(&self.model.with_extension("onnx.json"))?;
        let mut command = fenced(&self.binary);
        command.arg("--model").arg(&self.model).arg("--output-raw");
        let length = match pace {
            Pace::Normal => None,
            Pace::Slow => Some("1.2"),
            Pace::Fast => Some("0.8"),
        };
        if let Some(scale) = length {
            command.args(["--length-scale", scale]);
        }
        Some((command, rate))
    }

    pub(super) fn start(self, id: SpeechId, text: &str, pace: Pace) -> Result<Reply, NoVoice> {
        let line = line(text).ok_or(NoVoice::Unavailable)?;
        let cancel = Arc::new(AtomicBool::new(false));
        let stopped = cancel.clone();
        let (send, receive) = mpsc::sync_channel(256);
        let start = Instant::now();
        std::thread::Builder::new().name("call-voice".into()).spawn(move || {
            let Some((command, rate)) = self.command(pace) else { return };
            let complete = pump(command, line, &stopped, start, |bytes| {
                send.try_send(Chunk::Pcm(rate, bytes.to_vec())).is_ok()
            });
            if complete {
                let _ = send.try_send(Chunk::End);
            }
        }).map_err(|_| NoVoice::Unavailable)?;
        Ok(Reply { id, receive, cancel, start, began: None, output: None, done: false })
    }
}

fn line(text: &str) -> Option<Vec<u8>> {
    if text.len() > 8192 || text.trim().is_empty() || text.contains('\0') { return None; }
    let mut line = text.trim().replace(['\r', '\n'], " ").into_bytes();
    line.push(b'\n');
    Some(line)
}

fn local_file(path: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt as _;
    if !path.is_absolute() || crate::os_fs::is_far(path) || !path.is_file() { return false; }
    let Ok(name) = std::ffi::CString::new(path.as_os_str().as_bytes()) else { return false };
    // SAFETY: name is NUL terminated. statfs writes this plain record during the call.
    let mut stat: libc::statfs = unsafe { std::mem::zeroed() };
    unsafe { libc::statfs(name.as_ptr(), &mut stat) == 0 && stat.f_flags & libc::MNT_LOCAL as u32 != 0 }
}

fn sample_rate(path: &Path) -> Option<u32> {
    if !local_file(path) || path.metadata().ok()?.len() > 1_048_576 { return None; }
    let file = std::fs::File::open(path).ok()?;
    let data: serde_json::Value = serde_json::from_reader(std::io::BufReader::new(file.take(1_048_576))).ok()?;
    let rate = u32::try_from(data["audio"]["sample_rate"].as_u64()?).ok()?;
    (8_000..=48_000).contains(&rate).then_some(rate)
}

fn fenced(binary: &Path) -> Command {
    let mut command = Command::new(crate::fence::SANDBOX_EXEC);
    command.args(["-p", PROFILE]).arg(binary).env_clear().current_dir("/")
        .env("PATH", "/usr/bin:/bin").env("LANG", "en_US.UTF-8").env("PYTHONDONTWRITEBYTECODE", "1")
        .stderr(Stdio::null());
    command
}

// A private socket pair gives us nonblocking reads and writes even when a child stops
// taking input or never closes stdout. No listener or address is opened.
fn pump(mut command: Command, line: Vec<u8>, cancel: &AtomicBool, start: Instant, mut send: impl FnMut(&[u8]) -> bool) -> bool {
    if cancel.load(Ordering::Acquire) || start.elapsed() >= FIRST { return false; }
    let Ok((mut pipe, other)) = UnixStream::pair() else { return false };
    let Ok(input) = other.try_clone() else { return false };
    if pipe.set_nonblocking(true).is_err() { return false; }
    command.stdin(OwnedFd::from(input)).stdout(OwnedFd::from(other));
    let Ok(mut child) = command.spawn() else { return false };
    drop(command);
    let mut left = line.as_slice();
    let mut buffer = [0; 12_288];
    let mut total = 0;
    let mut ended = false;
    let mut sound = false;
    loop {
        if cancel.load(Ordering::Acquire) || start.elapsed() >= TOTAL || total == 0 && start.elapsed() >= FIRST {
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
            match pipe.read(&mut buffer) {
                Ok(0) => ended = true,
                Ok(n) => {
                    total += n;
                    sound |= buffer[..n].iter().any(|b| *b != 0);
                    if total > 2_880_000 || !send(&buffer[..n]) { break; }
                    continue;
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock => {}
                Err(_) => break,
            }
        }
        if ended {
            match child.try_wait() {
                Ok(Some(status)) => return status.success() && sound && total % 2 == 0 && left.is_empty(),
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
    Pcm(u32, Vec<u8>),
    End,
}

pub(super) struct Reply {
    pub(super) id: SpeechId,
    pub(super) began: Option<Instant>,
    receive: Receiver<Chunk>,
    cancel: Arc<AtomicBool>,
    start: Instant,
    output: Option<Output>,
    done: bool,
}

impl Reply {
    pub(super) fn poll(&mut self) -> Option<Spoke> {
        let failed = Some(Spoke::Failed(NoVoice::Unavailable));
        while !self.done {
            match self.receive.try_recv() {
                Ok(Chunk::Pcm(rate, bytes)) => {
                    let first = self.output.is_none();
                    if first { self.output = Output::at_rate(rate); }
                    let Some(output) = &mut self.output else { return failed };
                    if !output.push(&bytes) { return failed; }
                    if first { self.began = Some(Instant::now()); }
                }
                Ok(Chunk::End) => self.done = true,
                Err(TryRecvError::Disconnected) => return failed,
                Err(TryRecvError::Empty) if self.start.elapsed() >= TOTAL
                    || self.output.is_none() && self.start.elapsed() >= FIRST => return failed,
                Err(TryRecvError::Empty) => return None,
            }
        }
        let Some(output) = &self.output else { return failed };
        if output.busy() { None } else if output.failed() { failed } else { Some(Spoke::Finished) }
    }
}

impl Drop for Reply {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
    }
}

#[cfg(test)]
mod tests;
