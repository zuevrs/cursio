//! Cursio's own files, written whole or not at all, and through a link.
//!
//! A file in Cursio's folder that a person keeps in a dotfiles repository is a link (`~/.cursio/state.json` pointing into the
//! repository). A write that makes a new file beside the path and renames it over the path replaces the LINK with a plain file, and
//! the repository stops being the file that Cursio reads and writes. So the path is first followed to the file it stands for, and that
//! is what the new file replaces: the link stays a link, as it does for an agent's own file (`install::rewrite`).
//!
//! What a writer chooses is who may read the file (`Mode`) and whether it waits for the disk. `write` does wait, so that a power cut
//! cannot leave an empty file where a whole one was: the readers take an empty file for no data, and a person loses what it held.
//! `write_quick` does not, for a file that is written on the window's own thread or many times a second, where the wait (a full flush
//! on macOS, tens of milliseconds, more on a busy disk) is a stall that the file is not worth.

use std::fs::{DirBuilder, OpenOptions, Permissions};
use std::io::{Error, Result, Write as _};
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};

#[cfg(test)]
pub(crate) mod kit;
#[cfg(test)]
mod tests;

/// Who may use a file that is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// What `std::fs::write` gives a new file: 0666 less the mask of the process.
    Usual,
    /// These bits exactly, whatever the mask of the process takes off.
    Exact(u32),
}

/// The person alone, from the first byte.
pub const PRIVATE: Mode = Mode::Exact(0o600);

/// The most links followed by hand, which is what the system itself allows in a path (a ring of them is an error, not a wait).
const MOST_LINKS: usize = 32;

/// The file that `path` stands for: what it points at when it is a link (and what that points at, for as long as there are links),
/// and the path itself when it is not a link or is not there. A link to nowhere stands for the place it points at, so that a write
/// makes the file there and the link is the way to it again; a ring of links is an error.
pub fn resolved(path: &Path) -> Result<PathBuf> {
    if let Ok(real) = path.canonicalize() {
        return Ok(real);
    }
    // Not there, or a link to a file that is not: follow the links by hand to the place where the file would be.
    let mut at = path.to_path_buf();
    for _ in 0..MOST_LINKS {
        match std::fs::read_link(&at) {
            Ok(to) if to.is_absolute() => at = to,
            Ok(to) => at = at.parent().unwrap_or(Path::new("")).join(to),
            // Not a link, or nothing there: this is the place.
            Err(_) => return Ok(at),
        }
    }
    Err(Error::from_raw_os_error(libc::ELOOP))
}

/// Writes `bytes` as the whole of the file at `path`, or leaves the file as it was: the new file is made beside the one that `path`
/// stands for (`resolved`), is on the disk when it takes its place, and takes it by a rename. A folder that is missing is made for the
/// person alone (0700). A folder where the file should be is an error and nothing is made.
pub fn write(path: &Path, bytes: &[u8], mode: Mode) -> Result<()> {
    put(path, bytes, mode, true)
}

/// The same, but it does not wait for the disk: a power cut may leave the file empty or as it was before. For a file that is written
/// on the window's own thread or many times a second, or that is made again by whatever comes next.
pub fn write_quick(path: &Path, bytes: &[u8], mode: Mode) -> Result<()> {
    put(path, bytes, mode, false)
}

fn put(path: &Path, bytes: &[u8], mode: Mode, to_disk: bool) -> Result<()> {
    let target = resolved(path)?;
    if target.is_dir() {
        return Err(Error::from_raw_os_error(libc::EISDIR));
    }
    let folder = target.parent().filter(|folder| !folder.as_os_str().is_empty()).unwrap_or(Path::new("."));
    DirBuilder::new().recursive(true).mode(0o700).create(folder)?;
    let staging = staging_beside(&target);
    let written = stage(&staging, bytes, mode, to_disk).and_then(|()| std::fs::rename(&staging, &target));
    if written.is_err() {
        let _ = std::fs::remove_file(&staging);
    }
    written
}

/// A name of its own beside `target` for each write (the process and the write in it): two windows, or a window and a command, that
/// write the same file at the same moment would share a name that both write and one puts in place, the other failing.
fn staging_beside(target: &Path) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let mut name = target.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}-{}.part", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    target.with_file_name(name)
}

/// The new file, with its bytes and its mode from the first moment (one made with the usual mode and changed after is readable by
/// others for as long as the writing takes). What an earlier process with this number left at the name is taken away, not written into.
fn stage(staging: &Path, bytes: &[u8], mode: Mode, to_disk: bool) -> Result<()> {
    let _ = std::fs::remove_file(staging);
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    if let Mode::Exact(bits) = mode {
        options.mode(bits);
    }
    let mut file = options.open(staging)?;
    if let Mode::Exact(bits) = mode {
        // The mask of the process takes bits off the mode that a file is made with; the bits that were asked for are what this one has.
        file.set_permissions(Permissions::from_mode(bits))?;
    }
    file.write_all(bytes)?;
    if to_disk {
        #[cfg(test)]
        kit::SYNCED.with(|count| count.set(count.get() + 1));
        file.sync_all()?;
    }
    Ok(())
}
