use super::recorder::{Event, MAX_EVENTS};
use crate::atomic_file;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs;
use std::io::{self, Error, ErrorKind, Read};
use std::path::{Path, PathBuf};

const MAX_SESSIONS: usize = 20;
const MAX_BYTES: u64 = 128 * 1024;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Manifest {
    pub id: String,
    pub started_ms: u64,
    pub count: usize,
}

#[derive(Debug, Serialize)]
pub(super) struct Session {
    pub manifest: Manifest,
    pub events: Vec<Event>,
}

fn path_for(dir: &Path, id: &str) -> io::Result<PathBuf> {
    if id.is_empty() || id.len() > 96 || !id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')) {
        return Err(Error::new(ErrorKind::InvalidInput, "invalid trace id"));
    }
    Ok(dir.join(format!("trace-{id}.jsonl")))
}

fn check_folder(dir: &Path) -> io::Result<()> {
    if !crate::os_fs::is_private_folder(&fs::symlink_metadata(dir)?) {
        return Err(Error::new(ErrorKind::PermissionDenied, "unsafe trace folder"));
    }
    Ok(())
}

fn check_file(path: &Path) -> io::Result<()> {
    if !fs::symlink_metadata(path)?.is_file() {
        return Err(Error::new(ErrorKind::PermissionDenied, "unsafe trace file"));
    }
    Ok(())
}

fn invalid() -> Error {
    Error::new(ErrorKind::InvalidData, "invalid screen trace")
}

pub(super) fn load_session(data_dir: &Path, id: &str) -> io::Result<Session> {
    let dir = data_dir.join("screen-traces");
    let path = path_for(&dir, id)?;
    check_folder(&dir)?;
    check_file(&path)?;
    let mut text = String::new();
    fs::File::open(path)?.take(MAX_BYTES + 1).read_to_string(&mut text)?;
    if text.len() as u64 > MAX_BYTES {
        return Err(invalid());
    }
    let mut lines = text.lines();
    let manifest: Manifest = serde_json::from_str(lines.next().ok_or_else(invalid)?).map_err(|_| invalid())?;
    if manifest.id != id || manifest.count > MAX_EVENTS {
        return Err(invalid());
    }
    let events = lines.take(MAX_EVENTS + 1).map(serde_json::from_str).collect::<Result<Vec<Event>, _>>()
        .map_err(|_| invalid())?;
    if events.len() != manifest.count {
        return Err(invalid());
    }
    Ok(Session { manifest, events })
}

// Inspect all candidates before deleting any. A damaged log can still be cleaned.
fn candidates(data_dir: &Path) -> io::Result<Vec<String>> {
    let dir = data_dir.join("screen-traces");
    match check_folder(&dir) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        other => other?,
    }
    let mut ids = Vec::new();
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        if entry.file_type()?.is_symlink() {
            return Err(Error::new(ErrorKind::PermissionDenied, "link in trace folder"));
        }
        let name = entry.file_name();
        if let Some(id) = name.to_str().and_then(|s| s.strip_prefix("trace-")).and_then(|s| s.strip_suffix(".jsonl")) {
            check_file(&path_for(&dir, id)?)?;
            ids.push(id.to_owned());
        }
    }
    Ok(ids)
}

pub(super) fn list_sessions(data_dir: &Path) -> io::Result<Vec<Manifest>> {
    let mut sessions = Vec::new();
    for id in candidates(data_dir)? {
        sessions.push(load_session(data_dir, &id)?.manifest);
    }
    sessions.sort_by(|a, b| b.started_ms.cmp(&a.started_ms).then_with(|| b.id.cmp(&a.id)));
    Ok(sessions)
}

fn remove(data_dir: &Path, id: &str) -> io::Result<()> {
    let dir = data_dir.join("screen-traces");
    check_folder(&dir)?;
    let path = path_for(&dir, id)?;
    check_file(&path)?;
    fs::remove_file(path)
}

pub(super) fn clean_sessions(data_dir: &Path) -> io::Result<usize> {
    let ids = candidates(data_dir)?;
    for id in &ids {
        remove(data_dir, id)?;
    }
    Ok(ids.len())
}

pub(super) fn save_session(data_dir: &Path, started_ms: u64, events: &VecDeque<Event>) -> io::Result<()> {
    let dir = data_dir.join("screen-traces");
    atomic_file::private_folder(&dir)?;
    // Refuse unsafe or damaged stores before adding another file.
    list_sessions(data_dir)?;
    // Generate opaque IDs locally so no Thread name or agent input becomes a filename.
    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let id = format!("{started_ms}-{}-{nonce}", std::process::id());
    let path = path_for(&dir, &id)?;
    let mut bytes = Vec::new();
    serde_json::to_writer(&mut bytes, &Manifest { id, started_ms, count: events.len() })?;
    bytes.push(b'\n');
    for event in events {
        serde_json::to_writer(&mut bytes, event)?;
        bytes.push(b'\n');
    }
    // atomic_file::write follows links. Never pass an existing destination to it.
    match fs::symlink_metadata(&path) {
        Ok(_) => return Err(Error::new(ErrorKind::AlreadyExists, "trace id in use")),
        Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    atomic_file::write(&path, &bytes, atomic_file::PRIVATE)
}

pub(super) fn prune(data_dir: &Path) -> io::Result<()> {
    for old in list_sessions(data_dir)?.iter().skip(MAX_SESSIONS) {
        remove(data_dir, &old.id)?;
    }
    Ok(())
}
