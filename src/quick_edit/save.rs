//! Looking at a file again and writing it only when it is the file that was read.

use super::*;
use crate::atomic_file::{self, Mode};
use crate::os_fs::{MetadataExt as _, PermissionsExt as _};

/// What a look at a file found: the bytes, and what the disk says of them.
pub(super) struct Seen {
    /// The file that the path stands for once the links on the way are followed.
    pub target: PathBuf,
    pub meta: Metadata,
    pub bytes: Vec<u8>,
    pub revision: Revision,
    pub mode: u32,
}

/// What a look found when there was no file to read.
pub(super) enum Unseen {
    Gone(Gone),
    Refused(Refusal),
}

/// A path that has no file at it now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gone {
    /// Nothing is there: the file was deleted, or it has another name.
    Missing,
    /// Something that is not a file is.
    NotAFile,
}

impl Gone {
    pub fn words(self) -> String {
        match self {
            Gone::Missing => tr!("This file was deleted or moved.").to_string(),
            Gone::NotAFile => tr!("There is something that is not a file at this path now.").to_string(),
        }
    }
}

/// What the disk holds at a path now when it is not what was read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Changed {
    pub revision: Revision,
    pub mode: u32,
    /// The text of it, or why it is not for this (it grew past what is edited here, or is not text any more).
    pub now: Result<Decoded, Refusal>,
}

/// What a look at a file that was read says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Look {
    /// The same bytes (the file may have been touched, or replaced by a copy of itself): the revision as it is now, to keep.
    Same(Revision),
    Changed(Changed),
    Gone(Gone),
    /// There is a file and it is not for this any more.
    Refused(Refusal),
}

/// What a save came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Saved {
    /// The file holds the text now. This is what the next save is checked against.
    Written(Base),
    /// The text is what the file holds already, and nothing was written.
    Nothing,
    /// The file is not what was read: nothing was written, and this is what the disk holds.
    Conflict(Changed),
    /// There is no file at the path: nothing was written.
    Gone(Gone),
    /// The file is not for this any more: nothing was written.
    Refused(Refusal),
    /// The file changed while the new one was being made: nothing was written, and a look says what it is now.
    Raced,
    /// The system refused the write. The file is as it was and nothing is left beside it; this is why, in words.
    Failed(String),
}

/// A fact that the write's own check finds: the target is not the file that the bytes were checked against, any more.
#[derive(Debug)]
struct Raced;

impl std::fmt::Display for Raced {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("the file changed while it was being saved")
    }
}

impl std::error::Error for Raced {}

fn is_raced(error: &Error) -> bool {
    error.get_ref().is_some_and(|inner| inner.is::<Raced>())
}

/// Opens a file to read it without waiting: a pipe that nobody writes to would make `open` wait for ever, and `O_NONBLOCK` brings it back at once (a
/// regular file takes no notice). What is opened is looked at (`is_file`) before it is read.
fn open_nowait(path: &Path) -> std::io::Result<std::fs::File> {
    use crate::os_fs::OpenOptionsExt as _;
    std::fs::OpenOptions::new().read(true).custom_flags(crate::os_fs::O_NONBLOCK).open(path)
}

#[cfg(test)]
thread_local! {
    /// What a test does in the instants after the bytes of a file were read and before the file is told of (`see`): another program that puts another file at the name.
    pub(super) static AFTER_READ: std::cell::RefCell<Option<Box<dyn FnOnce()>>> = const { std::cell::RefCell::new(None) };
}

/// Reads the file at `path`, whole, and what the disk says of it. A file that is more than `MOST_BYTES` is not read past its first byte after them.
pub(super) fn see(path: &Path) -> Result<Seen, Unseen> {
    let refused = |error: &Error| Unseen::Refused(Refusal::unreadable(error));
    let target = atomic_file::resolved(path).map_err(|error| refused(&error))?;
    let file = match open_nowait(&target) {
        Ok(file) => file,
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => return Err(Unseen::Gone(Gone::Missing)),
        // Windows denies opening a directory as a file before we can ask the handle what it is.
        // Keep the original error unless the path itself confirms the replacement.
        Err(error) if error.kind() == ErrorKind::PermissionDenied && target.is_dir() => return Err(Unseen::Gone(Gone::NotAFile)),
        Err(error) => return Err(refused(&error)),
    };
    let meta = file.metadata().map_err(|error| refused(&error))?;
    if !meta.is_file() {
        return Err(Unseen::Gone(Gone::NotAFile));
    }
    if meta.len() > MOST_BYTES {
        return Err(Unseen::Refused(Refusal::TooBig));
    }
    // Which file it is, is asked of the file that is open and before its bytes are read: the name may lead to another file by the time they are.
    let id = held_identity_of(&file, &meta);
    let mut bytes = Vec::with_capacity(usize::try_from(meta.len()).unwrap_or_default());
    file.take(MOST_BYTES + 1).read_to_end(&mut bytes).map_err(|error| refused(&error))?;
    #[cfg(test)]
    if let Some(act) = AFTER_READ.with(|slot| slot.borrow_mut().take()) {
        act();
    }
    if !writable_len(bytes.len()) {
        return Err(Unseen::Refused(Refusal::TooBig));
    }
    let revision = Revision::of(&meta, id, &bytes);
    let mode = meta.permissions().mode() & 0o7777;
    Ok(Seen { target, meta, bytes, revision, mode })
}

/// Whether the file may be replaced by a new one, as the person's own: a file of theirs, with no other name, that their account can write in a folder
/// that their account can make a file in. What a replacement loses (who owns the file, its other names) it does not have to lose.
pub(super) fn allowed(target: &Path, meta: &Metadata) -> Result<(), Refusal> {
    if !meta.is_file() {
        return Err(Refusal::NotAFile);
    }
    if !crate::os_fs::is_owned_by_me(meta) {
        return Err(Refusal::NotYours);
    }
    if meta.nlink() > 1 {
        return Err(Refusal::Linked);
    }
    let folder = target.parent().filter(|folder| !folder.as_os_str().is_empty()).unwrap_or(Path::new("."));
    if std::fs::OpenOptions::new().write(true).open(target).is_err() || !crate::os_fs::can_write_into(folder, false) {
        return Err(Refusal::ReadOnly);
    }
    Ok(())
}

/// Looks at the file at `path` against what was read of it. A read of the disk, for a thread of its own.
pub fn look(path: &Path, was: &Revision) -> Look {
    match see(path) {
        Err(Unseen::Gone(gone)) => Look::Gone(gone),
        Err(Unseen::Refused(why)) => Look::Refused(why),
        Ok(seen) if seen.revision.hash == was.hash => Look::Same(seen.revision),
        Ok(seen) => Look::Changed(Changed { revision: seen.revision, mode: seen.mode, now: decode(&seen.bytes) }),
    }
}

/// Writes `edited` (with LF at every line end) over the file at `path`, which was read as `base`, when it is still that file and holds those bytes.
/// The new file is made beside it in the file's own format and mode, and is put in place by a rename after one last look at the target; a write that
/// fails changes nothing. A file that is not the one that was read is never written: it comes back as a `Conflict` with what it holds now.
pub fn save(path: &Path, base: &Base, edited: &str) -> Saved {
    let bytes = encode(edited, base.format);
    if !writable_len(bytes.len()) {
        return Saved::Refused(Refusal::TooBig);
    }
    let seen = match see(path) {
        Ok(seen) => seen,
        Err(Unseen::Gone(gone)) => return Saved::Gone(gone),
        Err(Unseen::Refused(why)) => return Saved::Refused(why),
    };
    if seen.revision.hash != base.revision.hash {
        return Saved::Conflict(Changed { revision: seen.revision, mode: seen.mode, now: decode(&seen.bytes) });
    }
    if bytes == seen.bytes {
        return Saved::Nothing;
    }
    if let Err(why) = allowed(&seen.target, &seen.meta) {
        return Saved::Refused(why);
    }
    let was = seen.revision;
    let put = atomic_file::write_checked(&seen.target, &bytes, Mode::Exact(seen.mode), |target| still(target, &was));
    written(put, &seen.target, &bytes, edited, base.format, seen.mode)
}

/// Puts the text back at a path that has no file now (the person's choice, after the file was deleted or moved): the new file is made only where
/// nothing is, with the mode that the file had.
pub fn write_again(path: &Path, base: &Base, edited: &str) -> Saved {
    let bytes = encode(edited, base.format);
    if !writable_len(bytes.len()) {
        return Saved::Refused(Refusal::TooBig);
    }
    let target = match atomic_file::resolved(path) {
        Ok(target) => target,
        Err(error) => return Saved::Failed(crate::io_words::why(&error)),
    };
    let put = atomic_file::write_checked(&target, &bytes, Mode::Exact(base.mode), |target| match std::fs::symlink_metadata(target) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        _ => Err(Error::other(Raced)),
    });
    written(put, &target, &bytes, edited, base.format, base.mode)
}

#[cfg(test)]
thread_local! {
    /// What a test does in the instants between the look at the target and the rename (`still`): another program that writes the file.
    pub(super) static MEANWHILE: std::cell::RefCell<Option<Box<dyn FnOnce()>>> = const { std::cell::RefCell::new(None) };
}

/// The last look before the new file takes its place: the target is the file, with the size and the time, that its bytes were read from.
fn still(target: &Path, was: &Revision) -> std::io::Result<()> {
    #[cfg(test)]
    if let Some(act) = MEANWHILE.with(|slot| slot.borrow_mut().take()) {
        act();
    }
    let Ok(meta) = std::fs::metadata(target) else { return Err(Error::other(Raced)) };
    let same = identity_of(&meta, target) == was.id && meta.len() == was.len && meta.modified().ok() == was.modified;
    if same { Ok(()) } else { Err(Error::other(Raced)) }
}

/// What a write came to, as a `Saved`: the file as it is when the write went through (what is checked at the next save), and for a write that did not, why.
fn written(put: std::io::Result<()>, target: &Path, bytes: &[u8], edited: &str, format: Format, mode: u32) -> Saved {
    match put {
        Ok(()) => {
            // The size and the time of the file that was put in place, and the hash of the bytes that were put: if another program writes it after this, the
            // next look finds it differs.
            let meta = std::fs::metadata(target).ok();
            let revision = Revision {
                id: meta.as_ref().and_then(|meta| identity_of(meta, target)),
                len: bytes.len() as u64,
                modified: meta.as_ref().and_then(|meta| meta.modified().ok()),
                hash: hash_of(bytes),
            };
            Saved::Written(Base { text: normalized(edited).into_owned(), format, revision, mode })
        }
        Err(error) if is_raced(&error) => Saved::Raced,
        Err(error) => Saved::Failed(crate::io_words::why(&error)),
    }
}
