//! Resolve native ids under the active grant, on the history worker only.
use super::Evidence;
use crate::assistant_find::access::{Disk, Ground};
use crate::assistant_space::messages::saved::{Job, Thread};
use crate::assistants::snapshot::Snapshot;
use crate::session_index::{self, Record};
use crate::sessions::{Product, codex, past_here};
use std::io::{BufRead, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

pub(crate) struct Transcript {
    pub record: Record,
    pub seen: Arc<Evidence>,
    pub inherited: usize,
}

/// The path in a fork header is a reference, never authority to read a file.
/// Only the worker's own list of scoped bindings supplies candidate paths.
fn header(file: &Path, session: &str, root: &Path) -> Option<(u64, Option<PathBuf>)> {
    let mut input = std::io::BufReader::new(std::fs::File::open(file).ok()?.take(64 * 1024));
    let mut line = Vec::new();
    let mut offset = 0;
    while input.read_until(b'\n', &mut line).ok()? != 0 {
        offset += line.len() as u64;
        if let Ok(value) = serde_json::from_slice::<serde_json::Value>(&line)
            && value.get("type").and_then(|kind| kind.as_str()) == Some("session") {
            if value.get("id")?.as_str()? != session || Path::new(value.get("cwd")?.as_str()?) != root {
                return None;
            }
            if value.get("continuationOf").and_then(|id| id.as_str()).is_some_and(|id| !id.is_empty()) {
                return Some((offset, None));
            }
            return match value.get("parentSession") {
                None | Some(serde_json::Value::Null) => Some((offset, None)),
                Some(path) => Some((offset, Some(PathBuf::from(path.as_str()?)))),
            };
        }
        line.clear();
    }
    None
}

fn resolve(job: &Job, snapshot: &Snapshot, thread: &Thread, product: Product) -> Option<PathBuf> {
    let scope = &job.key.scope;
    if job.stop.load(std::sync::atomic::Ordering::Relaxed) || !scope.permits(snapshot, thread) {
        return None;
    }
    product.resume_as_chat(&thread.session)?;
    let past = past_here(product, &scope.root, &thread.session)?;
    let file = past.file?;
    if past.product != product || past.id != thread.session || past.cwd != scope.root
        || thread.file.as_ref().is_some_and(|cached| cached != &file) {
        return None;
    }
    Some(file)
}

impl Transcript {
    pub fn load(job: &Job, snapshot: &Snapshot, thread: &Thread, product: Product, remaining: &mut u64, limit: u64) -> Option<Self> {
        let scope = &job.key.scope;
        let who = &scope.who;
        let kept = Disk.kept(&who.host, &who.agent, &who.account)?;
        let actual = kept.resolved()?;
        let file = resolve(job, snapshot, thread, product)?;
        if !kept.holds(&file) || !actual.holds(&file.canonicalize().ok()?) || !job.still_allowed() {
            return None;
        }
        let parts = if product == Product::Codex {
            codex::pieces(&file).into_iter().map(|part| (part.path, part.limit)).collect()
        } else {
            vec![(file.clone(), None)]
        };
        let permits = |path: &Path, real: &Path| kept.holds(path) && actual.holds(real);
        let mut seen = Evidence::inspect(parts, permits, remaining, limit)?;
        let mut prefix = 0;
        if matches!(product, Product::Omp | Product::Pi) && let (start, Some(parent)) = header(&file, &thread.session, &scope.root)? {
            // The session list can still be loading after restore. Resolve
            // missing paths by their scoped native ids, never by opening the
            // parent path from the header.
            let (other, path) = job.key.threads.iter()
                .filter(|other| *other != thread && other.file.as_ref().is_none_or(|file| file == &parent))
                .find_map(|other| {
                    let path = resolve(job, snapshot, other, product)?;
                    (path == parent).then_some((other, path))
                })?;
            if !job.still_allowed() {
                return None;
            }
            let source = Evidence::inspect([(path, None)], permits, remaining, limit)?;
            let (base, _) = header(&parent, &other.session, &scope.root)?;
            prefix = seen.fork(source, start, base)?;
        }
        let mut size = 0;
        let mut inherited = 0;
        let mut continued = false;
        let messages = seen.read(|path, end, rows| {
            if job.stop.load(std::sync::atomic::Ordering::Relaxed) {
                return None;
            }
            if product == Product::Codex && !codex::confirms_piece(path, &thread.session, &scope.root, continued) {
                return None;
            }
            continued = true;
            inherited = session_index::read_segment(product, path, end, rows, &mut size, prefix)?;
            Some(())
        })?;
        let (len, modified) = seen.latest();
        let at = modified.duration_since(UNIX_EPOCH).ok()?;
        let record = Record {
            product, file, messages, id: thread.session.clone(), cwd: scope.root.to_str()?.to_owned(),
            title: thread.session.clone(), at: at.as_secs(), len, stamp: at.as_nanos() as u64,
        };
        Some(Self { record, seen: Arc::new(seen), inherited })
    }
}
