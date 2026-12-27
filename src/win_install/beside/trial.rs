//! A successful stub exit proves creation of a process. Keep the switch
//! snapshot until the window passes the normal startup health check.
use super::{Install, checked_pointers, recovery, start_with};
use crate::atomic_file::{Mode, write_new};
use crate::win_install::{pointer_text, way_back_text};
use std::io;
use std::process::Command;
use std::time::SystemTime;

pub(super) const TRIAL: &str = ".cursio-update-trial";
// Persist the failure before either pointer moves. The restored window
// consumes this notice once, including after an interrupted reverse switch.
const FAILED: &str = ".cursio-update-failed";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Startup {
    Normal,
    Reopened,
    Restored,
    Blocked,
}

pub(super) fn clear(install: &Install) -> io::Result<()> {
    std::fs::remove_file(install.root().join(TRIAL))
}

pub(super) fn candidate_id(install: &Install, target: &str) -> io::Result<String> {
    let (disk, file) = recovery::identity(&install.stub())?;
    Ok(format!("trial-1 {disk} {file} {}", recovery::binding(install, target)?))
}

pub(super) fn prepare(install: &Install, record: &[u8], target: &str) -> io::Result<()> {
    // Bind the launcher and both builds. A later replacement in the same version folder
    // must not inherit the failed launch of its predecessor.
    let mut bytes = candidate_id(install, target)?.into_bytes();
    bytes.push(b'\n');
    bytes.extend_from_slice(record);
    if bytes.len() as u64 > recovery::MAX_RECORD || decode(install, &bytes)?.1.target != target {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let path = install.root().join(TRIAL);
    let previous = recovery::read(install, TRIAL)?;
    if let Some(failed) = recovery::read(install, FAILED)? {
        if previous.as_ref() != Some(&failed) || !failed.starts_with(b"trial-1 ") {
            return Err(io::ErrorKind::InvalidData.into());
        }
        std::fs::remove_file(install.root().join(FAILED))?;
    }
    if let Some(previous) = previous {
        // A new explicit update can supersede an earlier snapshot even if
        // its folders have since been pruned. Never unlink unrelated data.
        if !previous.starts_with(b"trial-1 ") {
            return Err(io::ErrorKind::InvalidData.into());
        }
        clear(install)?;
    }
    if !write_new(&path, &bytes, Mode::Usual)? {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    Ok(())
}

/// Only retire the trial of the window that passed the health timer.
/// A delayed timer from a leaving window cannot retire a newer switch.
pub(crate) fn healthy() {
    let Some(install) = std::env::current_exe().ok().and_then(|exe| super::install_around(&exe)) else {
        return;
    };
    let _ = retire(&install, env!("CARGO_PKG_VERSION"));
}

fn decode<'a>(install: &Install, bytes: &'a [u8]) -> io::Result<(&'a [u8], recovery::Snapshot<'a>)> {
    let invalid = || io::Error::from(io::ErrorKind::InvalidData);
    let (candidate, record) = std::str::from_utf8(bytes).map_err(|_| invalid())?.split_once('\n').ok_or_else(invalid)?;
    let snapshot = recovery::snapshot(install, record.as_bytes())?;
    if candidate != candidate_id(install, snapshot.target)? {
        return Err(invalid());
    }
    Ok((record.as_bytes(), snapshot))
}

pub(super) fn retire(install: &Install, version: &str) -> io::Result<()> {
    let _writer = install.writer()?;
    if install.running.as_ref().is_some_and(|(ran, _)| ran == version)
        && install.current().as_deref() == Some(version)
        && recovery::read(install, FAILED)?.is_none()
        && let Some(bytes) = recovery::read(install, TRIAL)?
        && decode(install, &bytes)?.1.target == version
    {
        clear(install)?;
    }
    Ok(())
}

pub(crate) fn startup(tried: Option<String>, failed_since: impl FnOnce(SystemTime) -> bool) -> Startup {
    let Some(version) = tried else { return Startup::Normal };
    let Some(install) = std::env::current_exe().ok().and_then(|exe| super::install_around(&exe)) else {
        return Startup::Normal;
    };
    inspect(&install, &version, failed_since, |command| {
        crate::open_door::leaving(true);
        let result = command.status();
        if !result.as_ref().is_ok_and(|status| status.success()) {
            crate::open_door::leaving(false);
        }
        result
    }).unwrap_or(Startup::Blocked)
}

pub(super) fn inspect(
    install: &Install,
    version: &str,
    failed_since: impl FnOnce(SystemTime) -> bool,
    run: impl FnOnce(&mut Command) -> io::Result<std::process::ExitStatus>,
) -> io::Result<Startup> {
    // The stub can start the first child before the parent releases the
    // writer. No failed launch means that child has nothing to reverse.
    let path = install.root().join(TRIAL);
    let modified = match path.symlink_metadata() {
        Ok(meta) if meta.is_file() => meta.modified()?,
        Ok(_) => return Err(io::ErrorKind::InvalidData.into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Startup::Normal),
        Err(error) => return Err(error),
    };
    // A replacement may keep the timestamp on coarse file systems.
    let Some(bytes) = recovery::read(install, TRIAL)? else { return Ok(Startup::Normal) };
    if install.running.as_ref().is_some_and(|(ran, _)| ran == version) && !failed_since(modified) {
        return Ok(Startup::Normal);
    }
    // The restored child can also beat the stub exit. Its parent holds
    // the writer through that exit, but never waits for the child window.
    // Wait only for a matching return and recheck ownership under the lock.
    let mut writer = install.writer();
    if writer.as_ref().is_err_and(|error| error.kind() == io::ErrorKind::WouldBlock)
        && install.running.as_ref().is_some_and(|(ran, _)| ran != version)
        && recovery::read(install, FAILED)?.as_ref() == Some(&bytes)
    {
        for delay in [10, 20, 40, 80, 160, 320] {
            std::thread::sleep(std::time::Duration::from_millis(delay));
            writer = install.writer();
            if !writer.as_ref().is_err_and(|error| error.kind() == io::ErrorKind::WouldBlock) {
                break;
            }
        }
    }
    let _writer = writer?;
    if recovery::read(install, TRIAL)?.as_ref() != Some(&bytes) || path.symlink_metadata()?.modified()? != modified {
        return Ok(Startup::Normal);
    }
    let invalid = || io::Error::from(io::ErrorKind::InvalidData);
    let (running, _) = install.running.as_ref().ok_or_else(invalid)?;
    let now = checked_pointers(install)?;
    // A user may already have selected another build and removed the
    // abandoned target. Only a pending return needs the source window.
    if now.ran.as_ref() != Some(running) {
        return Ok(Startup::Normal);
    }
    let failed = recovery::read(install, FAILED)?;
    if running != version && failed.is_none() {
        return Ok(Startup::Normal);
    }
    let (record, recovery::Snapshot { source, target, older, cut }) = decode(install, &bytes)?;
    if target != version || (running != source && running != target) {
        return Ok(Startup::Normal);
    }
    if failed.as_ref().is_some_and(|receipt| receipt != &bytes) {
        return Err(invalid());
    }
    let back = (!older.is_empty()).then_some(older);
    let kept = way_back_text(source, back).ok_or_else(invalid)?;
    // A different handoff can select the same versions with another history.
    // Never drain its receipt on behalf of this trial.
    if recovery::read(install, recovery::RECEIPT)?.is_some_and(|pending| pending != record) {
        return Err(invalid());
    }
    if running == source && failed.is_some() {
        let previous = if cut { Some(kept.as_bytes().to_vec()) } else { back.and_then(pointer_text).map(String::into_bytes) };
        if now.current != pointer_text(source).map(String::into_bytes)
            || (now.previous != previous && now.previous.as_deref() != Some(kept.as_bytes()))
        {
            return Err(invalid());
        }
        recovery::recover(install)?;
        if checked_pointers(install)?.previous != previous {
            return Err(invalid());
        }
        std::fs::remove_file(install.root().join(FAILED))?;
        let _ = clear(install);
        return Ok(Startup::Restored);
    }
    if running != target || now.current != pointer_text(target).map(String::into_bytes) || now.way_back.as_deref() != Some(source) {
        return Ok(Startup::Normal);
    }
    if now.previous != pointer_text(source).map(String::into_bytes) && now.previous.as_deref() != Some(kept.as_bytes()) {
        return Err(invalid());
    }
    // Drain any deferred spawn acknowledgement before reusing the normal
    // reverse switch. Its receipt also covers a cut between pointer writes.
    recovery::recover(install)?;
    if failed.is_none() && !write_new(&install.root().join(FAILED), &bytes, Mode::Usual)? {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    if install.current().as_deref() == Some(target) {
        if !write_new(&install.root().join(recovery::RECEIPT), record, Mode::Usual)? {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        recovery::recover(install)?;
    }
    if install.current().as_deref() != Some(source) {
        return Err(invalid());
    }
    // Only the installed stub can launch. No command or path from a receipt.
    start_with(install, run).map_err(io::Error::other)?;
    Ok(Startup::Reopened)
}
