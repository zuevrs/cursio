//! What the host last made of each plugin's `plugin.toml`, kept for as long as the file stands.
//!
//! The host looks at every plugin's folder every two seconds (`discover_one`), and the window looks again whenever the list of plugins changes. The manifest of a plugin that gives many scenes is big (the
//! one of the scenes that the app carries is 344 KB), and it was read, digested and parsed at every one of those looks, for a file that had not moved. So a look asks the file's stamp first
//! (`run_files::Stamp`: device, inode, size and the times of writing and of change): a file that had been left alone for two seconds when it was read, and still has that stamp, gives what was made of it with
//! no read, no digest and no parse. A file whose stamp has moved is read and its digest taken (the digest is what an approval pins), and it is parsed only when the digest is not the one that was kept: a file
//! that was touched, or saved again with the same words, costs no parse. Where a system does not name its files (`Stamp::names_a_file`: Windows) the stamp stands for nothing, and every look reads the file and
//! takes its digest, but still parses only when the digest has moved.
//!
//! What is kept is the parse of a text for a folder's name (`parse_manifest` asks for those two and for nothing else: no disk, no clock), so it stands for the text whatever else the folder holds. What the
//! folder holds besides the manifest (the digest of the program, the files of Luau code) is asked again at every look, as it always was.

use super::PluginManifest;
use super::run_files::Stamp;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

/// How many manifests are kept at most, and how many bytes of text between them: a host sees a few dozen plugins, and a run of tests many folders. What is parsed from a text is a few times as big as it.
pub(super) const KEPT_AT_MOST: usize = 64;
pub(super) const KEPT_BYTES: usize = 4 << 20;

/// What a look made of one manifest: its digest, its text, and the parse of the text for the folder.
#[derive(Clone)]
pub(super) struct Standing {
    pub sha: String,
    pub raw: Arc<str>,
    pub parsed: Arc<Result<PluginManifest, String>>,
}

struct Kept {
    path: PathBuf,
    folder: String,
    /// The stamp the file had when it was read, if it had been left alone for two seconds by then (`Stamp::at_rest`): the stamp of a file that was written a moment before says nothing of the next write.
    stamp: Option<Stamp>,
    standing: Standing,
}

/// Does `work` with what was made of the manifests that were looked at, the one looked at longest ago first. The host keeps one such list for the whole program. A test has one for each thread (as the
/// statics of the other tests have), so that the manifests that the other tests of a run look at at the same time, and the many that one test makes to show the bounds, do not push out what a test is counting on.
fn with_kept<R>(work: impl FnOnce(&mut Vec<Kept>) -> R) -> R {
    #[cfg(not(test))]
    {
        static KEPT: std::sync::Mutex<Vec<Kept>> = std::sync::Mutex::new(Vec::new());
        work(&mut KEPT.lock().unwrap_or_else(|poisoned| poisoned.into_inner()))
    }
    #[cfg(test)]
    {
        thread_local! {
            static KEPT: std::cell::RefCell<Vec<Kept>> = const { std::cell::RefCell::new(Vec::new()) };
        }
        KEPT.with(|kept| work(&mut kept.borrow_mut()))
    }
}

/// What stands for the manifest at `path` of the folder `folder` while its stamp is the one it had when it was read at rest: nothing for a file that was changed since, or that a system cannot name.
pub(super) fn standing(path: &Path, folder: &str, stamp: &Stamp) -> Option<Standing> {
    if !stamp.names_a_file() {
        return None;
    }
    with_kept(|kept| {
        let at = kept.iter().position(|held| held.path == path)?;
        if kept[at].folder != folder || kept[at].stamp.as_ref() != Some(stamp) {
            return None;
        }
        // The one that is looked at goes to the end, so that the ones that are not looked at any more are the first to go.
        let held = kept.remove(at);
        let standing = held.standing.clone();
        kept.push(held);
        Some(standing)
    })
}

/// The parse that was made of the manifest at `path` when its text had this digest and was parsed for this folder: a file that was written again with the same words, or only touched, needs none.
pub(super) fn parsed_before(path: &Path, folder: &str, sha: &str) -> Option<Arc<Result<PluginManifest, String>>> {
    with_kept(|kept| {
        let held = kept.iter().find(|held| held.path == path)?;
        (held.folder == folder && held.standing.sha == sha).then(|| held.standing.parsed.clone())
    })
}

/// Keeps what a look made of the manifest at `path`, with the stamp that the file had before it was read and the moment `now` of the look.
pub(super) fn keep(path: &Path, folder: &str, stamp: &Stamp, now: SystemTime, standing: &Standing) {
    let at_rest = stamp.names_a_file() && stamp.at_rest(now);
    with_kept(|kept| {
        kept.retain(|held| held.path != path);
        kept.push(Kept { path: path.to_path_buf(), folder: folder.to_string(), stamp: at_rest.then_some(*stamp), standing: standing.clone() });
        let mut bytes: usize = kept.iter().map(|held| held.standing.raw.len()).sum();
        while kept.len() > 1 && (kept.len() > KEPT_AT_MOST || bytes > KEPT_BYTES) {
            bytes -= kept.remove(0).standing.raw.len();
        }
    });
}

/// Lets go of what was kept for the manifest at `path`: the file is gone, or is one that is not read.
pub(super) fn forget(path: &Path) {
    with_kept(|kept| kept.retain(|held| held.path != path));
}

/// The bytes of the manifest at `path`: the one call of a look that reads, so that a test can count the reads.
pub(super) fn read(path: &Path) -> std::io::Result<Vec<u8>> {
    #[cfg(test)]
    READS.with(|reads| reads.set(reads.get() + 1));
    std::fs::read(path)
}

/// The parse of a manifest's text for a folder: the one call of a look that parses, so that a test can count the parses.
pub(super) fn parse(raw: &str, folder: &str) -> Result<PluginManifest, String> {
    #[cfg(test)]
    PARSES.with(|parses| parses.set(parses.get() + 1));
    super::parse_manifest(raw, folder)
}

#[cfg(test)]
thread_local! {
    /// How many manifests this thread has read and parsed (a test says whether a look did it again).
    static READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static PARSES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many manifests this thread has read so far.
#[cfg(test)]
pub(super) fn reads() -> usize {
    READS.with(std::cell::Cell::get)
}

/// How many manifests this thread has parsed so far.
#[cfg(test)]
pub(super) fn parses() -> usize {
    PARSES.with(std::cell::Cell::get)
}

/// How many manifests are kept, and how many bytes of text they hold between them (what this thread has looked at).
#[cfg(test)]
pub(super) fn held() -> (usize, usize) {
    with_kept(|kept| (kept.len(), kept.iter().map(|held| held.standing.raw.len()).sum()))
}
