//! Pipe raw PCM to the existing WinMM output, without a console window.
//! Only the supervisor owns the child. Cancellation never waits on pipe I/O.
use super::*;

pub(super) fn local_file(path: &Path) -> bool {
    path.is_absolute() && !crate::os_fs::is_far(path) && path.is_file()
}

pub(super) fn piper_program(path: &Path) -> bool {
    local_file(path) && path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
}

pub(super) fn fenced(binary: &Path) -> Command {
    let mut command = crate::os_exec::command(binary);
    if let Some(dir) = binary.parent() { command.current_dir(dir); }
    command.env_clear().env("SystemRoot", std::env::var("SystemRoot").unwrap_or_default())
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    command
}

pub(super) fn pump(mut command: Command, line: Vec<u8>, cancel: &AtomicBool, start: Instant,
    mut send: impl FnMut(&[u8]) -> bool) -> bool {
    if cancel.load(Ordering::Acquire) || start.elapsed() >= FIRST { return false }
    let Ok(mut child) = command.spawn() else { return false };
    let mut input = child.stdin.take().unwrap();
    let mut output = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::sync_channel(4);
    let worker = std::thread::Builder::new().name("piper-pcm".into()).spawn(move || {
        if input.write_all(&line).is_err() { return }
        drop(input);
        let mut bytes = [0; 12_288];
        let mut frames = pcm::Frames::default();
        let mut total = 0;
        loop {
            let offset = frames.prefix(&mut bytes);
            let Ok(n) = output.read(&mut bytes[offset..]) else { return };
            if n == 0 {
                if frames.complete() { let _ = tx.send(None); }
                return;
            }
            total += n;
            if total > 2_880_000 || !frames.push(&bytes[..offset+n], |chunk| tx.send(Some(chunk.to_vec())).is_ok()) {
                return;
            }
        }
    });
    let mut started = false;
    let mut ended = false;
    while worker.is_ok() && !cancel.load(Ordering::Acquire) && start.elapsed() < if started { TOTAL } else { FIRST } {
        if ended {
            match child.try_wait() {
                Ok(Some(status)) => return status.success(),
                Ok(None) => std::thread::sleep(Duration::from_millis(8)),
                Err(_) => break,
            }
        } else {
            match rx.recv_timeout(Duration::from_millis(8)) {
                Ok(Some(bytes)) if send(&bytes) => started = true,
                Ok(None) => ended = true,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                _ => break,
            }
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    false
}
