//! What a file viewer is given of the file that the person chose, and what is looked at before it is given (`[[file_viewers]]`, `file_viewers`).
//!
//! The viewer is Luau code, and it is given the TEXT of ONE file and nothing else: the file's name (never its folder), its ending, how many bytes it has and the first `MAX_BYTES` of it as text, and
//! what the person has typed in the fields of the viewer's own document. It has no path to open, no folder to list and no way to ask for another file: the window reads the file itself, on a thread of
//! its own, and the code is called with what was read. The grant is read-only and bounded in every way that can be bounded: one file, a head of at most `MAX_BYTES` of it (a bigger file is given by its head
//! and the viewer is told that it is cut), text that is UTF-8 (a file that has a NUL or bytes that are no text is refused, and a cut that falls inside a letter drops the letter), and nothing is written or
//! run in the name of what the file holds. A file of another Computer is not fetched: only a file of this computer is ever read here.
//!
//! The file is looked at before it is read, and what is looked at is the file as the disk has it NOW and not as a menu listed it a moment ago: the path is followed to the real file (`os_fs::canonical`), the
//! real file lies inside the project that was named, once links are followed (a link that leaves the project is refused, though its name lies in it), it is a plain file (a folder, a pipe or a device
//! is not), and the file that is opened is the file that was looked at (its identity, size and time written do not change between the look and the opening). With the file open the way to it is followed
//! once more, and the file that is held must be the one that the way leads to now, inside the project (a name that was put to a link, or to another file, after it was judged is not the file that was judged).
//! A file that is not there is `Gone`.

use super::*;
use serde_json::Value;
use std::io::Read;

/// The most bytes of a file that a viewer is given: the head of a bigger one, with `Granted::cut` set.
pub const MAX_BYTES: usize = 256 * 1024;

/// How many fields of the viewer's document keep what the person typed, and the most bytes of each (a filter is a few words).
pub const STATE_FIELDS: usize = 8;
pub const STATE_BYTES: usize = 1024;

/// What a viewer is given of a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Granted {
    /// The file's name, without its folder.
    pub name: String,
    /// Its ending in lower case, or nothing.
    pub ending: String,
    /// How many bytes the file has.
    pub size: u64,
    /// The text is the head of a bigger file.
    pub cut: bool,
    pub text: String,
}

/// Why a file is not given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The file is not there (any more), or the way to it cannot be followed.
    Gone,
    /// It is a folder, a pipe, a device or the like: a viewer draws a plain file.
    NotAFile,
    /// It is not inside the project that was named, once links are followed.
    Outside,
    /// It holds bytes that are not text (a NUL, or what is not UTF-8).
    NotText,
    /// The disk would not give it, in the words of the system (`io_words::why`).
    Unreadable(String),
}

/// Whether the two looks at a file are of one file: on a Unix its device and number, and everywhere its size and the time it was written.
fn same_file(a: &std::fs::Metadata, b: &std::fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if (a.dev(), a.ino()) != (b.dev(), b.ino()) {
            return false;
        }
    }
    a.len() == b.len() && a.modified().ok() == b.modified().ok()
}

/// What the file that is held open is on its disk, whatever it is called (`meta` is what it said of itself): its device and number on a Unix, its volume and number on Windows. None where the system gives none.
fn held_identity(file: &std::fs::File, meta: &std::fs::Metadata) -> Option<(u64, u64)> {
    #[cfg(unix)]
    {
        let _ = file;
        crate::os_fs::file_identity(meta)
    }
    #[cfg(windows)]
    {
        let _ = meta;
        crate::os_query::held_identity(file)
    }
}

/// What the name `path` leads to is on its disk, in the same two numbers (`meta` is what the system said of it).
fn named_identity(path: &Path, meta: &std::fs::Metadata) -> Option<(u64, u64)> {
    #[cfg(unix)]
    {
        let _ = path;
        crate::os_fs::file_identity(meta)
    }
    #[cfg(windows)]
    {
        let _ = meta;
        crate::os_query::file_identity(path)
    }
}

fn failed(error: &std::io::Error) -> Refusal {
    if error.kind() == std::io::ErrorKind::NotFound { Refusal::Gone } else { Refusal::Unreadable(crate::io_words::why(error)) }
}

/// Opens `file` for reading and nothing else, and on a Unix without waiting for a writer (a pipe that was put in a file's place after it was looked at is not waited for).
fn open(file: &Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK);
    }
    options.open(file)
}

/// The file at `path` for a viewer, as the project at `root` holds it: looked at (see the top of this file), then read from its start, at most `MAX_BYTES` of it.
pub fn read(root: &Path, path: &Path) -> Result<Granted, Refusal> {
    read_up_to(root, path, MAX_BYTES)
}

/// The moments of a read at which a test puts the file's place to something else, as a program that is quick enough could: after the way to the file was followed, after the file was looked at, and after
/// it was opened. A read that a person asked for goes through them without a pause.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stage {
    Resolved,
    Looked,
    Opened,
}

/// `path` followed to the real file, which lies inside `root` (as `os_fs::canonical` has it) and is not the root itself.
fn inside(root: &Path, path: &Path) -> Result<PathBuf, Refusal> {
    let file = crate::os_fs::canonical(path).map_err(|error| failed(&error))?;
    if file == root || !file.starts_with(root) {
        return Err(if file == root { Refusal::NotAFile } else { Refusal::Outside });
    }
    Ok(file)
}

/// `read` with the most bytes that is said, so that a test need not write a quarter of a megabyte.
pub(crate) fn read_up_to(root: &Path, path: &Path, most: usize) -> Result<Granted, Refusal> {
    read_between(root, path, most, |_| {})
}

/// `read_up_to` that calls `between` at each `Stage`, so that a test can change what lies at the file's place at the very moment that matters.
pub(crate) fn read_between(root: &Path, path: &Path, most: usize, mut between: impl FnMut(Stage)) -> Result<Granted, Refusal> {
    let root = crate::os_fs::canonical(root).map_err(|_| Refusal::Gone)?;
    let file = inside(&root, path)?;
    between(Stage::Resolved);
    let looked = std::fs::metadata(&file).map_err(|error| failed(&error))?;
    if !looked.is_file() {
        return Err(Refusal::NotAFile);
    }
    between(Stage::Looked);
    let mut opened = open(&file).map_err(|error| failed(&error))?;
    let held = opened.metadata().map_err(|error| failed(&error))?;
    if !held.is_file() || !same_file(&looked, &held) {
        return Err(Refusal::Gone);
    }
    between(Stage::Opened);
    // The name was followed to a file and judged before the file was opened, and a name can be put to another file in between: a link out of the project, a folder, a new file. The file that is held is
    // the one that the name leads to NOW, inside the project, or it is not read.
    let file = inside(&root, &file)?;
    let now = std::fs::metadata(&file).map_err(|error| failed(&error))?;
    let moved = held_identity(&opened, &held).zip(named_identity(&file, &now)).is_some_and(|(held, now)| held != now);
    if !now.is_file() || moved {
        return Err(Refusal::Gone);
    }
    let size = held.len();
    let mut bytes = Vec::with_capacity(usize::try_from(size).unwrap_or(usize::MAX).min(most));
    (&mut opened).take(most as u64).read_to_end(&mut bytes).map_err(|error| failed(&error))?;
    let cut = size > bytes.len() as u64;
    if bytes.contains(&0) {
        return Err(Refusal::NotText);
    }
    let text = match std::str::from_utf8(&bytes) {
        Ok(text) => text.to_string(),
        // A cut that fell inside a letter: the head ends with the letter before it.
        Err(error) if cut && error.error_len().is_none() => String::from_utf8_lossy(&bytes[..error.valid_up_to()]).into_owned(),
        Err(_) => return Err(Refusal::NotText),
    };
    // The mark that some programs write first to say that a file is UTF-8 is no part of its words.
    let text = text.strip_prefix('\u{feff}').map(str::to_string).unwrap_or(text);
    let name = file.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let ending = file.extension().map(|ending| ending.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    Ok(Granted { name, ending, size, cut, text })
}

impl Granted {
    /// The argument of the viewer's function: the file as the plugin sees it, and what the person has typed in the fields of its document. There is no path in it.
    pub fn argument(&self, viewer: &str, state: &BTreeMap<String, String>) -> Value {
        json!({
            "viewer": viewer,
            "file": { "name": self.name, "ending": self.ending, "size": self.size, "cut": self.cut, "text": self.text },
            "state": state,
        })
    }
}

/// What the person typed in the field `id` of the viewer's document, kept for the next asking: at most `STATE_FIELDS` fields, each cut to `STATE_BYTES` at the end of a whole letter. A field that
/// would be the ninth is not kept.
pub fn keep(state: &mut BTreeMap<String, String>, id: &str, text: &str) {
    if state.len() >= STATE_FIELDS && !state.contains_key(id) {
        return;
    }
    state.insert(id.to_string(), crate::graphemes::head_bytes(text, STATE_BYTES).to_string());
}
