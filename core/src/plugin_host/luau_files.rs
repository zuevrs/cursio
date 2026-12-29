//! The Luau files of a Luau plugin's folder, and one digest of what they hold (b2707).
//!
//! An approval pins a Luau plugin's code as it pins a program (`run_files`): the person turned on the `init.luau` AND the files that were there for it to load, so a `.luau` file that is edited,
//! added or taken away is `Needs approval` as a changed `plugin.toml` is. A program's approval pins the files that its `run` line names; a Luau plugin names none (its code loads other code by
//! paths of its own), so EVERY file of the folder whose name ends in `.luau`, in any case of letters and at any depth, the folders that begin with a dot among them, is pinned: what the loader may
//! read (`LUAU_EXTENSION`) is what is pinned, and a file with another ending is never read as code. Nothing else of the folder is looked at but to find those files.
//!
//! A link is followed, as `run_files` follows one: what it leads to is what would be read, so what it leads to is what is pinned. A folder that a link leads into is looked into once, so a link
//! that leads back is no loop. The digest is of the names of the files (below the plugin's folder, with `/`) and of what each holds, in the order of the names: the same code under another
//! name is another plugin, and the same files in another place are the same digest, so that a folder that is installed keeps the approval it was looked at with. A file that was left alone is not
//! read again (`run_files::file_digest` keeps what was read, with the file's own stamp).
//!
//! What the folder holds is held: `MAX_LUAU_FILES` files, `MAX_LUAU_BYTES` bytes of them, `MAX_LUAU_ENTRIES` entries looked at to find them; and a Luau plugin has `LUAU_ENTRY`, which starts
//! it. A folder that is over a cap or has no entry is no Luau plugin's folder, and `pin` says why in words (the discovery makes the manifest invalid with them, and the install refuses the
//! folder with them). Nothing here runs or loads code.
//!
//! What the loader does with this, in a window (`Bundle`, b2711): it reads each file ONCE, and hashes what it read; a file that is read again after the pin was made may hold other code than the
//! person approved. And it refuses a path that leads out of the plugin's folder: a link out of it is pinned here by what it leads to, but the loader is the one that says where a plugin may read.

#[cfg(feature = "luau")]
use super::run_files::bytes_digest;
use super::run_files::{MAX_READ, file_digest};
use crate::plugin_proto::{LUAU_ENTRY, LUAU_EXTENSION, MAX_LUAU_BYTES, MAX_LUAU_ENTRIES, MAX_LUAU_FILES};
#[cfg(feature = "luau")]
use std::collections::BTreeMap;
use std::collections::HashSet;
#[cfg(feature = "luau")]
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The caps of what a folder holds, as `pin` holds it: a test says smaller ones than a plugin is given.
#[derive(Clone, Copy, Debug)]
struct Caps {
    files: usize,
    bytes: u64,
    entries: usize,
}

const CAPS: Caps = Caps { files: MAX_LUAU_FILES, bytes: MAX_LUAU_BYTES, entries: MAX_LUAU_ENTRIES };

/// Whether a name ends in `.luau`, in any case of letters. The ending alone is looked at: a file called `.luau` and one called `x.tar.luau` are Luau files, `luau` is not, and neither is `x.luau.txt`.
fn is_luau_name(name: &std::ffi::OsStr) -> bool {
    let bytes = name.as_encoded_bytes();
    let ending = LUAU_EXTENSION.len() + 1;
    bytes.len() >= ending && bytes[bytes.len() - ending] == b'.' && bytes[bytes.len() - LUAU_EXTENSION.len()..].eq_ignore_ascii_case(LUAU_EXTENSION.as_bytes())
}

/// The Luau files of the folder `dir`, each with the name it has below it (`lib/util.luau`) and where it is, in the order of the names. The words that say what is wrong when the folder is
/// over a cap or cannot be read.
fn find(dir: &Path, caps: Caps) -> Result<Vec<(String, PathBuf)>, String> {
    let mut found: Vec<(String, PathBuf)> = Vec::new();
    let (mut bytes, mut looked_at) = (0u64, 0usize);
    // The folders that a link led into, by where they really are, and the folder itself: each is looked into once, so that a link that leads back is no loop.
    let mut led_into: HashSet<PathBuf> = HashSet::new();
    if let Ok(real) = std::fs::canonicalize(dir) {
        led_into.insert(real);
    }
    let mut pending: Vec<(PathBuf, String)> = vec![(dir.to_path_buf(), String::new())];
    while let Some((folder, prefix)) = pending.pop() {
        let unread = |err: std::io::Error| format!("a Luau plugin's folder cannot be read ({})", crate::io_words::why(&err));
        let mut entries = std::fs::read_dir(&folder).map_err(unread)?.collect::<Result<Vec<_>, _>>().map_err(unread)?;
        // The order that the folder gives its entries in is the disk's: the names are taken in their own order, so that which of two ways to one folder is looked into does not change the digest.
        entries.sort_by_key(|entry| entry.file_name());
        let mut folders = Vec::new();
        for entry in entries {
            looked_at += 1;
            if looked_at > caps.entries {
                return Err(format!("a Luau plugin's folder holds more than {} files and folders (a Luau plugin is a few files)", caps.entries));
            }
            let name = entry.file_name();
            let path = entry.path();
            let rel = format!("{prefix}{}", name.to_string_lossy());
            let Ok(kind) = entry.file_type() else { continue };
            let by_link = kind.is_symlink();
            // What the entry is once a link is followed: a link that leads nowhere is neither.
            let (is_dir, is_file, len) = if by_link {
                std::fs::metadata(&path).map_or((false, false, 0), |meta| (meta.is_dir(), meta.is_file(), meta.len()))
            } else if kind.is_dir() {
                (true, false, 0)
            } else if kind.is_file() && is_luau_name(&name) {
                (false, true, std::fs::metadata(&path).map_or(0, |meta| meta.len()))
            } else {
                (false, false, 0)
            };
            if is_dir {
                if by_link && !std::fs::canonicalize(&path).is_ok_and(|real| led_into.insert(real)) {
                    continue;
                }
                folders.push((path, format!("{rel}/")));
            } else if is_luau_name(&name) && (is_file || by_link) {
                // A link that leads nowhere is pinned all the same, as `gone`: the day it leads somewhere is a change.
                bytes = bytes.saturating_add(len);
                if bytes > caps.bytes {
                    return Err(format!("a Luau plugin's Luau files weigh at most {} MiB together, and its folder has more", caps.bytes >> 20));
                }
                found.push((rel, path));
                if found.len() > caps.files {
                    return Err(format!("a Luau plugin holds at most {} Luau files, and its folder has more", caps.files));
                }
            }
        }
        // The folders are looked into in the order of their names (the stack gives the last pushed first).
        pending.extend(folders.into_iter().rev());
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(found)
}

/// The entry has to be a file that can be read, by the name that the loader asks for it: a folder of that name, or a link that leads nowhere, starts nothing.
fn check_entry(dir: &Path, found: &[(String, PathBuf)]) -> Result<(), String> {
    if !found.iter().any(|(rel, _)| rel == LUAU_ENTRY) || !std::fs::metadata(dir.join(LUAU_ENTRY)).is_ok_and(|meta| meta.is_file()) {
        return Err(format!("a Luau plugin starts from `{LUAU_ENTRY}` in its folder, and there is none"));
    }
    Ok(())
}

/// The digest of Luau files that are given as (the name below the folder, the digest of what the file holds) in the order of the names. It is the one way that `pin` and a `Bundle` both write it,
/// so that the digest of the code that was read is the digest of the code that an approval pinned.
fn digest_of(files: &[(String, String)]) -> String {
    // A version of the way it is written, so that a later way is another digest and not a half-read one.
    let mut lines = String::from("luau-files 1\n");
    for (rel, digest) in files {
        lines.push_str(rel);
        lines.push('\0');
        lines.push_str(digest);
        lines.push('\n');
    }
    crate::sha256::hex(lines.as_bytes())
}

/// One digest of the Luau files of the folder `dir` at `now`, with each file read up to `max_read` bytes and the folder held to `caps`; the words that say why the folder is no Luau plugin's.
fn pin_with(dir: &Path, now: SystemTime, max_read: u64, caps: Caps) -> Result<String, String> {
    let found = find(dir, caps)?;
    check_entry(dir, &found)?;
    let files: Vec<(String, String)> = found.iter().map(|(rel, path)| (rel.clone(), file_digest(path, now, max_read))).collect();
    Ok(digest_of(&files))
}

/// One digest of every Luau file of the folder `dir`, which an approval pins beside the manifest's hash; or the words that say why the folder is no Luau plugin's (no `init.luau`, more files than a
/// plugin holds, a folder that cannot be read).
pub fn pin(dir: &Path) -> Result<String, String> {
    pin_with(dir, SystemTime::now(), MAX_READ, CAPS)
}

#[cfg(test)]
pub(super) fn pin_small(dir: &Path, files: usize, bytes: u64, entries: usize) -> Result<String, String> {
    pin_with(dir, SystemTime::now(), MAX_READ, Caps { files, bytes, entries })
}

/// Why a file could not be taken into a bundle.
#[cfg(feature = "luau")]
enum ReadFault {
    /// It could not be opened or read.
    Unread,
    /// It holds more than the folder's caps allow: it was written to since the folder was looked at.
    Grew,
}

/// A file's bytes, read once, and no more of them than `most`.
#[cfg(feature = "luau")]
fn read_whole(path: &Path, most: u64) -> Result<Vec<u8>, ReadFault> {
    let mut bytes = Vec::new();
    std::fs::File::open(path).and_then(|file| file.take(most + 1).read_to_end(&mut bytes)).map_err(|_| ReadFault::Unread)?;
    if bytes.len() as u64 > most {
        return Err(ReadFault::Grew);
    }
    Ok(bytes)
}

/// The code of a Luau plugin as a window runs it (b2711): every `.luau` file of the plugin's folder, read ONCE, and the digest of the bytes that were read.
///
/// `pin` says what a person approved by reading the folder, and a loader that read it again could be handed other code, since a file may be written between the two reads. A window
/// does not run the folder: it reads a bundle, judges the approval by `digest` of THAT read, and runs only the bytes that the bundle holds (`luau_host::Spec::bundle`), so the code
/// that runs is the code that was approved, whatever happens to the folder after. The digest is written as `pin` writes it (`digest_of`, and `run_files::bytes_digest` for each file), so
/// the two agree for a folder that is left alone.
///
/// A link that leads out of the folder is pinned by what it leads to, as `pin` pins it, and is never served: the loader refuses a file that is not inside the folder, and a bundle
/// keeps that refusal beside the digest (`refusal`). It is the window's, which has the engine (the `luau` feature): the session server does not read a plugin's code to run it.
#[cfg(feature = "luau")]
pub struct Bundle {
    /// What each file that may be loaded holds, by its name below the folder with its ending (`lib/util.luau`).
    served: BTreeMap<String, Vec<u8>>,
    /// The files that are pinned and not served, with the words that say why.
    refused: BTreeMap<String, &'static str>,
    digest: String,
}

#[cfg(feature = "luau")]
impl Bundle {
    /// Reads the folder `dir`, held to the same caps as `pin`, with the same words for a folder that is no Luau plugin's.
    pub fn read(dir: &Path) -> Result<Bundle, String> {
        Bundle::read_with(dir, CAPS)
    }

    fn read_with(dir: &Path, caps: Caps) -> Result<Bundle, String> {
        let found = find(dir, caps)?;
        check_entry(dir, &found)?;
        let root = std::fs::canonicalize(dir).map_err(|err| format!("a Luau plugin's folder cannot be opened ({})", crate::io_words::why(&err)))?;
        let (mut served, mut refused, mut pinned) = (BTreeMap::new(), BTreeMap::new(), Vec::with_capacity(found.len()));
        for (rel, path) in found {
            // What `file_digest` says of a file that is gone, or that cannot be read, is what the bundle pins for it too.
            let (digest, bytes) = match std::fs::metadata(&path) {
                Err(_) => ("gone".to_string(), None),
                Ok(meta) if !meta.is_file() => ("unreadable".to_string(), None),
                Ok(_) => match read_whole(&path, caps.bytes) {
                    Ok(bytes) => (bytes_digest(&bytes), Some(bytes)),
                    Err(ReadFault::Grew) => return Err(format!("{rel} grew while it was read, and a Luau plugin's Luau files weigh at most {} MiB together", caps.bytes >> 20)),
                    Err(ReadFault::Unread) => ("unreadable".to_string(), None),
                },
            };
            pinned.push((rel.clone(), digest));
            match bytes {
                None => {
                    refused.insert(rel, "cannot be read");
                }
                Some(bytes) if std::fs::canonicalize(&path).is_ok_and(|real| real.starts_with(&root)) => {
                    served.insert(rel, bytes);
                }
                Some(_) => {
                    refused.insert(rel, "is outside the plugin's folder");
                }
            }
        }
        Ok(Bundle { served, refused, digest: digest_of(&pinned) })
    }

    /// The digest of what was read, which is `pin`'s for a folder that was not changed in between.
    pub fn digest(&self) -> &str {
        &self.digest
    }

    /// What the file called `name` (below the folder, with its ending) holds, when the loader may serve it.
    pub fn file(&self, name: &str) -> Option<&[u8]> {
        self.served.get(name).map(Vec::as_slice)
    }

    /// Why a file that is pinned is not served: it leads out of the folder, or cannot be read.
    pub fn refusal(&self, name: &str) -> Option<&'static str> {
        self.refused.get(name).copied()
    }

    /// The names of the files that are served, in order.
    #[cfg(test)]
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.served.keys().map(String::as_str)
    }

    #[cfg(test)]
    pub(super) fn read_small(dir: &Path, files: usize, bytes: u64, entries: usize) -> Result<Bundle, String> {
        Bundle::read_with(dir, Caps { files, bytes, entries })
    }
}
