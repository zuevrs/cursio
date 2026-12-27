//! The writer disappears with the process. Keep the missing second line
//! across apply_locked's final shortening of previous, until the stub answers.
//! Recovery can only select the source already named by previous. It never
//! supplies an executable, a command line or permission to launch.
use super::{Install, Pointers, checked_pointers, restore};
use crate::atomic_file::{Mode, write_new};
use crate::win_install::{is_version, pointer_text, read_pointer, way_back_text};
use std::io;

pub(super) const RECEIPT: &str = ".cursio-restart";

// Used only if Windows refuses to delete the receipt after a successful
// spawn. A locked receipt must not undo an acknowledged restart.
const STARTED: &str = ".cursio-restart-started";

pub(super) fn binding(install: &Install, source: &str) -> io::Result<String> {
    let (running, origin) = install.running.as_ref().ok_or(io::ErrorKind::InvalidData)?;
    let exe = install.local_program(source).ok_or(io::ErrorKind::NotFound)?;
    if install.local_program(running).is_none_or(|program| !origin.matches(install.root(), &program)) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let (volume, root) = identity(install.root())?;
    let (disk, file) = identity(&exe)?;
    Ok(format!("restart-1 {volume} {root} {disk} {file} {source}"))
}

pub(in crate::win_install) fn identity(path: &std::path::Path) -> io::Result<(u64, u64)> {
    #[cfg(windows)]
    let id = crate::os_query::file_identity(path);
    #[cfg(unix)]
    let id = crate::os_fs::file_identity(&path.symlink_metadata()?);
    id.ok_or_else(|| io::ErrorKind::InvalidData.into())
}

fn stamp(path: &std::path::Path) -> io::Result<String> {
    let meta = path.symlink_metadata()?;
    if !meta.is_file() || meta.len() == 0 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let (disk, file) = identity(path)?;
    let changed = meta.modified()?.duration_since(std::time::UNIX_EPOCH).map_err(io::Error::other)?.as_nanos();
    Ok(format!("{disk:x}:{file:x}:{:x}:{changed:x}", meta.len()))
}

// A version folder can be reused by setup before the first child starts.
// Record the selected files before moving either pointer.
fn switch_owner(install: &Install, source: &str, target: &str) -> io::Result<String> {
    let program = |version| install.local_program(version).ok_or(io::ErrorKind::NotFound);
    let from = stamp(&program(source)?)?;
    let to = stamp(&program(target)?)?;
    let stub = stamp(&install.stub())?;
    let (volume, root) = identity(install.root())?;
    Ok(format!("restart-2 {volume:x}:{root:x} {from} {to} {stub}"))
}

// The previous pointer will become actionable again on rollback. Setup
// can reuse that folder independently of either side of the current switch.
fn history_owner(install: &Install, source: &str, target: &str, older: &str) -> io::Result<String> {
    let owner = switch_owner(install, source, target)?;
    if older.is_empty() {
        return Ok(owner);
    }
    let program = install.local_program(older).ok_or(io::ErrorKind::NotFound)?;
    Ok(format!("restart-3 {} {older} {owner}", stamp(&program)?))
}

pub(super) fn remember(install: &Install, before: &Pointers, target: &str) -> io::Result<Vec<u8>> {
    if !same_install(install) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let source = before.ran.as_deref().ok_or(io::ErrorKind::InvalidData)?;
    if install.running.as_ref().is_none_or(|(ran, _)| !ran.eq_ignore_ascii_case(source)) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let older = before.way_back.as_deref().filter(|name| install.local_program(name).is_some()).unwrap_or("");
    // A previous cut can itself be the snapshot. Keep both lines when
    // restoring it, including the case where there is no older build.
    let cut = before.previous.as_deref().and_then(read_pointer).is_some_and(|first| first.eq_ignore_ascii_case(source));
    let layout = if cut { "cut" } else { "plain" };
    let text = format!("{}\n{source}\n{target}\n{older}\n{layout}\n", history_owner(install, source, target, older)?);
    if !write_new(&install.root().join(RECEIPT), text.as_bytes(), Mode::Usual)? {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    Ok(text.into_bytes())
}

pub(super) const MAX_RECORD: u64 = 512;

pub(super) fn read(install: &Install, name: &str) -> io::Result<Option<Vec<u8>>> {
    match install.root().join(name).symlink_metadata() {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
        // Five bounded ASCII fields. Refuse a redirected or unrelated file.
        Ok(meta) if !meta.is_file() || meta.len() > MAX_RECORD => Err(io::ErrorKind::InvalidData.into()),
        Ok(_) => install.read_record(name),
    }
}

fn same_install(install: &Install) -> bool {
    install.running.as_ref().is_some_and(|(source, origin)| {
        install.local_program(source).is_some_and(|exe| origin.matches(install.root(), &exe))
    })
}

pub(super) fn owns(install: &Install, record: &[u8]) -> bool {
    same_install(install) && read(install, RECEIPT).is_ok_and(|bytes| bytes.as_deref() == Some(record))
}

pub(super) fn finish(install: &Install, record: &[u8]) -> io::Result<()> {
    if !owns(install, record) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    std::fs::remove_file(install.root().join(RECEIPT))
}

pub(super) fn commit(install: &Install, record: &[u8]) -> io::Result<()> {
    if finish(install, record).is_ok() {
        return Ok(());
    }
    if !same_install(install) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    if !write_new(&install.root().join(STARTED), record, Mode::Usual)? {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    Ok(())
}

/// Ordinary restarts have no authority to finish a pending upgrade.
pub(in crate::win_install) fn before_open(install: &Install) -> io::Result<()> {
    match install.root().join(RECEIPT).symlink_metadata() {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
        Ok(_) => {}
    }
    if install.running.is_some() {
        return resume(install);
    }
    let here = super::install_around(&std::env::current_exe()?).filter(|here| here.root() == install.root()).ok_or(io::ErrorKind::InvalidData)?;
    resume(&here)
}

pub(super) fn resume(install: &Install) -> io::Result<()> {
    let _writer = install.writer()?;
    recover(install)
}

pub(super) struct Snapshot<'a> {
    pub(super) source: &'a str,
    pub(super) target: &'a str,
    pub(super) older: &'a str,
    pub(super) cut: bool,
}

pub(super) fn snapshot<'a>(install: &Install, bytes: &'a [u8]) -> io::Result<Snapshot<'a>> {
    let invalid = || io::Error::from(io::ErrorKind::InvalidData);
    let text = std::str::from_utf8(bytes).map_err(|_| invalid())?;
    let mut lines = text.split('\n');
    let owner = lines.next().ok_or_else(invalid)?;
    let source = lines.next().filter(|name| is_version(name)).ok_or_else(invalid)?;
    let target = lines.next().filter(|name| is_version(name)).ok_or_else(invalid)?;
    let older = lines.next().filter(|name| name.is_empty() || is_version(name)).ok_or_else(invalid)?;
    let cut = match lines.next() {
        Some("cut") => true,
        Some("plain") => false,
        _ => return Err(invalid()),
    };
    if lines.next() != Some("") || lines.next().is_some() || source.eq_ignore_ascii_case(target) {
        return Err(invalid());
    }
    // Earlier trials carry the target and launcher identities in their
    // outer record. A standalone old receipt lacks that proof.
    if !same_install(install) {
        return Err(invalid());
    }
    if owner.starts_with("restart-1 ") {
        if owner != binding(install, source)? {
            return Err(invalid());
        }
        let expected = super::trial::candidate_id(install, target)?;
        let trial = read(install, super::trial::TRIAL)?.ok_or_else(invalid)?;
        if trial.strip_prefix(expected.as_bytes()).and_then(|tail| tail.strip_prefix(b"\n")) != Some(bytes) {
            return Err(invalid());
        }
    } else if owner.starts_with("restart-3 ") {
        if owner != history_owner(install, source, target, older)? {
            return Err(invalid());
        }
    } else if owner != switch_owner(install, source, target)? {
        return Err(invalid());
    }
    Ok(Snapshot { source, target, older, cut })
}

/// Only called under the install writer. Both the forward and reverse switch
/// can stop between writes. A later setup owns any other pair of pointers.
pub(super) fn recover(install: &Install) -> io::Result<()> {
    let invalid = || io::Error::from(io::ErrorKind::InvalidData);
    let pending = read(install, RECEIPT)?;
    let started = read(install, STARTED)?;
    let Some(bytes) = pending.as_deref().or(started.as_deref()) else { return Ok(()) };
    let Snapshot { source, target, older, cut } = snapshot(install, bytes)?;
    let now = checked_pointers(install)?;
    let active = now.ran.as_deref().ok_or_else(invalid)?;
    // A direct click on the installed stub after a crash can already
    // be running the target. That does not grant consent. Only the parent
    // which saw the successful stub exit commits the switch.
    // The child cannot take this writer until the parent lets go.
    let (running, _) = install.running.as_ref().ok_or_else(invalid)?;
    if !running.eq_ignore_ascii_case(source) && !(active == target && running.eq_ignore_ascii_case(target)) {
        return Err(invalid());
    }
    if let Some(ack) = started.as_deref() {
        // A crash between the two removals can leave just the acknowledgement.
        // It can veto a rollback of this exact pair, never select a build.
        if ack != bytes || active != target || now.way_back.as_deref() != Some(source) {
            return Err(invalid());
        }
        if pending.is_some() {
            finish(install, bytes)?;
        }
        return std::fs::remove_file(install.root().join(STARTED));
    }
    let back = (!older.is_empty()).then_some(older);
    if back.is_some_and(|version| install.local_program(version).is_none()) {
        return Err(invalid());
    }
    let kept = way_back_text(source, back).ok_or_else(invalid)?;
    let first = pointer_text(source).ok_or_else(invalid)?;
    if active == target {
        if now.current != pointer_text(target).map(String::into_bytes)
            || ![first.as_bytes(), kept.as_bytes()].contains(&now.previous.as_deref().unwrap_or_default())
        {
            return Err(invalid());
        }
    } else if !active.eq_ignore_ascii_case(source) {
        return Err(invalid());
    }
    let was = Pointers {
        current: Some(first.into_bytes()),
        previous: if cut { Some(kept.into_bytes()) } else { back.and_then(pointer_text).map(String::into_bytes) },
        ran: Some(source.into()),
        way_back: back.map(str::to_owned),
    };
    restore(install, &was, target).map_err(io::Error::other)?;
    finish(install, bytes)
}
