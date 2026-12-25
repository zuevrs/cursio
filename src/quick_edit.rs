//! A text file of a project, changed in place from the file panel and written back so that only what the person typed is different.
//!
//! This is the logic of it with no window in it: what a file must be to be edited here (a regular file of the person's own, all of it in the
//! text, in an encoding that is written back as it was read), how it is read (`read`: the text with its line ends turned to LF, and the `Format`
//! that turns them back), how it is written (`save`: the file is looked at again, and a file that is not the one that was read is never written
//! over), and what is done when it is not (`carry`: the person's changes and the disk's are put side by side, and the person says which of their
//! own go onto what the disk holds now).
//!
//! The rules that keep a person's file safe, each with a test beside it:
//! - A file is edited here only when ALL of it is in the text: nothing cut at the size or the lines that the panel shows, no byte that is not
//!   text, no line end of two kinds that a round trip would turn into one.
//! - What was read is what is written back: the encoding (UTF-8 with a mark or without, UTF-16), the line ends and a last line that has no end.
//! - The write is a new file beside the old one, with the old one's mode, put in place by a rename, and made only when the target is still
//!   the same file with the same bytes (`Revision`). A target that is not (changed, replaced, moved, taken away) is never written: the caller gets
//!   what the disk holds now and decides.
//! - A write that fails leaves the file as it was and nothing beside it.

mod carry;
mod save;

#[cfg(test)]
mod carry_tests;
#[cfg(test)]
mod save_tests;
#[cfg(test)]
mod tests;

pub use carry::Carry;
pub use save::{Changed, Gone, Look, Saved, look, save, write_again};

use std::borrow::Cow;
use std::fs::Metadata;
use std::io::{Error, ErrorKind, Read as _};
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

/// The most bytes of a file that is edited here. The text lives in the window whole, with its undo, and every key of the person lays it out again.
pub const MOST_BYTES: u64 = 1 << 20;
/// The most lines of a file that is edited here (the panel reads the first 20,000 of a bigger one, and then it shows only a part).
pub const MOST_LINES: usize = 20_000;
/// The most bytes of one line: the line of a bundle that a tool wrote is one row that the window shapes whole.
pub const MOST_LINE: usize = 20_000;

/// How a file's bytes stand for its text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    Utf8,
    /// UTF-8 with the three bytes of a mark in front, which a person's tool put there and that a save keeps.
    Utf8Mark,
    Utf16Le,
    Utf16Be,
}

/// What ends a line in the file. The text that the window holds has LF at every end, whatever this is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Newline {
    Lf,
    Crlf,
    /// A lone CR, the line end of the Macs before OS X.
    Cr,
}

/// What a file's bytes are besides the text of them: put back at the write, so that a change of one line is a change of one line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Format {
    pub encoding: Encoding,
    pub newline: Newline,
}

/// The text of a file with the way it is kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decoded {
    /// All of the file, with LF at every line end.
    pub text: String,
    pub format: Format,
}

/// Why a file is not edited here. Each is a plain fact about the file; the words are `words`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// A folder, a pipe, a socket or a device.
    NotAFile,
    /// A link whose end is not in the project.
    Outside,
    /// A file with more than one name on the disk: a write that puts a new file in its place would split them.
    Linked,
    /// A file that another account owns.
    NotYours,
    /// A file that the person's account cannot write.
    ReadOnly,
    TooBig,
    TooLong,
    LongLine,
    /// A byte that is no text, a text in an encoding that is not told apart here, or a zero.
    NotText,
    /// Line ends of two kinds in one file.
    MixedEnds,
    /// What the system said of a read that failed.
    Unreadable(String),
}

impl Refusal {
    /// What a person is told.
    pub fn words(&self) -> String {
        match self {
            Refusal::NotAFile => tr!("This is not a regular file.").to_string(),
            Refusal::Outside => tr!("This file is a link to a place outside the project.").to_string(),
            Refusal::Linked => tr!("This file has other names on the disk, and a save would split them.").to_string(),
            Refusal::NotYours => tr!("Another account owns this file.").to_string(),
            Refusal::ReadOnly => tr!("This file is read-only.").to_string(),
            Refusal::TooBig => tr!("This file is too big to edit here.").to_string(),
            Refusal::TooLong => tr!("This file has too many lines to edit here.").to_string(),
            Refusal::LongLine => tr!("This file has a line that is too long to edit here.").to_string(),
            Refusal::NotText => tr!("This file is not text that a save would write back as it is.").to_string(),
            Refusal::MixedEnds => tr!("This file mixes kinds of line ends, which a save would make one.").to_string(),
            Refusal::Unreadable(why) => tr_f!("The file could not be read: {why}", why = why),
        }
    }

    fn unreadable(error: &Error) -> Refusal {
        Refusal::Unreadable(crate::io_words::why(error))
    }
}

/// What the disk had of a file when it was read: enough to tell later whether it is still the same file with the same bytes in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Revision {
    /// The device and the number of the file on it, which are the same through a link and a rename. None where the system gives none.
    pub id: Option<(u64, u64)>,
    pub len: u64,
    pub modified: Option<SystemTime>,
    /// A hash of every byte: the word that settles it where the size and the time are the same.
    pub hash: u64,
}

impl Revision {
    /// `id` is that of the file that the bytes were read from (`held_identity_of`), and `meta` what that file said of itself.
    fn of(meta: &Metadata, id: Option<(u64, u64)>, bytes: &[u8]) -> Revision {
        Revision { id, len: bytes.len() as u64, modified: meta.modified().ok(), hash: hash_of(bytes) }
    }
}

/// What a file is as it was read: the text to edit, how to write it back, and what the disk had.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Base {
    pub text: String,
    pub format: Format,
    pub revision: Revision,
    /// The bits of the file's mode, which the file that replaces it has too.
    pub mode: u32,
}

impl Base {
    /// What the disk holds, taken as it is now (a file that was changed outside and is the base of what comes next).
    pub fn of(changed: &Changed) -> Option<Base> {
        let now = changed.now.as_ref().ok()?;
        Some(Base { text: now.text.clone(), format: now.format, revision: changed.revision, mode: changed.mode })
    }
}

#[cfg(test)]
thread_local! {
    /// What a test does in the instants after `read` has seen the file and before its text is in the window: another program that writes the file.
    pub(crate) static AFTER_SEEN: std::cell::RefCell<Option<Box<dyn FnOnce()>>> = const { std::cell::RefCell::new(None) };
}

/// Reads a file of the project to edit it, or says why it is not for this. A read of the disk: it is not for the window's own thread.
pub fn read(root: &Path, rel: &str) -> Result<Base, Refusal> {
    let path = place(root, rel)?;
    let seen = match save::see(&path) {
        Ok(seen) => seen,
        Err(save::Unseen::Gone(Gone::NotAFile)) => return Err(Refusal::NotAFile),
        Err(save::Unseen::Gone(Gone::Missing)) => return Err(Refusal::Unreadable(tr!("it is not there").to_string())),
        Err(save::Unseen::Refused(why)) => return Err(why),
    };
    #[cfg(test)]
    if let Some(act) = AFTER_SEEN.with(|slot| slot.borrow_mut().take()) {
        act();
    }
    save::allowed(&seen.target, &seen.meta)?;
    let Decoded { text, format } = decode(&seen.bytes)?;
    Ok(Base { text, format, revision: seen.revision, mode: seen.mode })
}

/// The path of a file of the project when its name is a name inside it and what it leads to (a link) is inside too.
fn place(root: &Path, rel: &str) -> Result<PathBuf, Refusal> {
    let inside = !rel.is_empty() && Path::new(rel).components().all(|part| matches!(part, Component::Normal(_)));
    if !inside {
        return Err(Refusal::Outside);
    }
    let path = root.join(rel);
    let real = crate::os_fs::canonicalize(&path).map_err(|error| Refusal::unreadable(&error))?;
    let top = crate::os_fs::canonicalize(root).map_err(|error| Refusal::unreadable(&error))?;
    if real.starts_with(&top) { Ok(path) } else { Err(Refusal::Outside) }
}

/// The device and the number of the file that a name leads to now, as the system tells them for that kind of file (`meta` is what the system said of it). The viewer asks the same of the file that it
/// follows, so that it and a save agree on which file it is (`Stamp` in `workspace/card/preview.rs`).
pub(crate) fn identity_of(meta: &Metadata, path: &Path) -> Option<(u64, u64)> {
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

/// The same for a file that is held open (`meta` is what it said of itself): the number of the file whose bytes are being read, which is not the number of what its name leads to if another program puts
/// another file at the name meanwhile. A save checks the file at the name against the number, the size and the time that were taken down, so the number must be that of the file that was read.
pub(crate) fn held_identity_of(file: &std::fs::File, meta: &Metadata) -> Option<(u64, u64)> {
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

/// A hash of the bytes of a file. It is kept in memory for as long as the window runs and is never written, so the hasher need not be the same in another build.
pub fn hash_of(bytes: &[u8]) -> u64 {
    use std::hash::{Hash as _, Hasher as _};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

/// What a file's bytes say, as text and as a format, or why they are not for this.
pub fn decode(bytes: &[u8]) -> Result<Decoded, Refusal> {
    let (encoding, text) = if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        (Encoding::Utf8Mark, utf8(rest)?)
    } else if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        (Encoding::Utf16Le, utf16(rest, u16::from_le_bytes)?)
    } else if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        (Encoding::Utf16Be, utf16(rest, u16::from_be_bytes)?)
    } else {
        (Encoding::Utf8, utf8(bytes)?)
    };
    if text.contains('\0') {
        return Err(Refusal::NotText);
    }
    let newline = newline_of(&text)?;
    let text = to_lf(&text, newline).into_owned();
    // The lines of a text are the line ends and the last line when it has no end of its own.
    let lines = text.bytes().filter(|byte| *byte == b'\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'));
    if lines > MOST_LINES {
        return Err(Refusal::TooLong);
    }
    if text.split('\n').any(|line| line.len() > MOST_LINE) {
        return Err(Refusal::LongLine);
    }
    Ok(Decoded { text, format: Format { encoding, newline } })
}

fn utf8(bytes: &[u8]) -> Result<String, Refusal> {
    std::str::from_utf8(bytes).map(str::to_owned).map_err(|_| Refusal::NotText)
}

fn utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> Result<String, Refusal> {
    if bytes.len() % 2 != 0 {
        return Err(Refusal::NotText);
    }
    let units = bytes.chunks_exact(2).map(|pair| unit([pair[0], pair[1]]));
    char::decode_utf16(units).collect::<Result<String, _>>().map_err(|_| Refusal::NotText)
}

/// The one kind of line end a text has (LF for a text with no line end at all), or a refusal for a text that has more than one.
fn newline_of(text: &str) -> Result<Newline, Refusal> {
    let (mut crlf, mut lf, mut cr) = (0usize, 0usize, 0usize);
    let mut bytes = text.bytes().peekable();
    while let Some(byte) = bytes.next() {
        match byte {
            b'\r' if bytes.peek() == Some(&b'\n') => {
                crlf += 1;
                bytes.next();
            }
            b'\r' => cr += 1,
            b'\n' => lf += 1,
            _ => {}
        }
    }
    match (crlf > 0, lf > 0, cr > 0) {
        (false, false, false) | (false, true, false) => Ok(Newline::Lf),
        (true, false, false) => Ok(Newline::Crlf),
        (false, false, true) => Ok(Newline::Cr),
        _ => Err(Refusal::MixedEnds),
    }
}

/// The text with LF at every line end, from a text that has the kind of line end `from` (and only that).
fn to_lf(text: &str, from: Newline) -> Cow<'_, str> {
    match from {
        Newline::Lf => Cow::Borrowed(text),
        Newline::Crlf => Cow::Owned(text.replace("\r\n", "\n")),
        Newline::Cr => Cow::Owned(text.replace('\r', "\n")),
    }
}

/// The text with LF at every line end, from whatever the window's field holds (a paste may bring CRLF or CR into it).
pub fn normalized(text: &str) -> Cow<'_, str> {
    if !text.contains('\r') {
        return Cow::Borrowed(text);
    }
    Cow::Owned(text.replace("\r\n", "\n").replace('\r', "\n"))
}

/// The bytes of a text (with LF at every line end) in the format that its file has.
pub fn encode(text: &str, format: Format) -> Vec<u8> {
    let text = normalized(text);
    let text: Cow<str> = match format.newline {
        Newline::Lf => text,
        Newline::Crlf => Cow::Owned(text.replace('\n', "\r\n")),
        Newline::Cr => Cow::Owned(text.replace('\n', "\r")),
    };
    match format.encoding {
        Encoding::Utf8 => text.into_owned().into_bytes(),
        Encoding::Utf8Mark => [&[0xEF, 0xBB, 0xBF][..], text.as_bytes()].concat(),
        Encoding::Utf16Le => [&[0xFF, 0xFE][..], &text.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>()].concat(),
        Encoding::Utf16Be => [&[0xFE, 0xFF][..], &text.encode_utf16().flat_map(u16::to_be_bytes).collect::<Vec<u8>>()].concat(),
    }
}

/// Whether a file of that many bytes is one that is read here and so one that may be written here: a file that a save makes is never a file that the next read refuses.
pub(crate) fn writable_len(len: usize) -> bool {
    len as u64 <= MOST_BYTES
}
