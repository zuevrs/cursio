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
//!
//! A file that is there and cannot be read is not the same as no file: the write that comes next would take it away with whatever it
//! held, and what it held is what the person could not get again. `set_aside` keeps it beside itself as `NAME.bad` first, the one way
//! that every writer of Cursio's own files does it.
//!
//! A file of the person's that a writer is about to replace or take away (an agent's settings, the patch file of dsh) is kept first in
//! the same way: `keep_copy` makes the copy, with the mode that the file has and on the disk, and the writer goes on only when it returns.

#[cfg(any(test, test_support))]
use std::cell::Cell;
use std::fs::{DirBuilder, File, OpenOptions};
#[cfg(all(any(test, test_support), unix))]
use std::fs::Permissions;
use std::io::{Error, ErrorKind, Read as _, Result, Write as _};
use crate::os_fs::{DirBuilderExt as _, OpenOptionsExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

#[cfg(any(test, test_support))]
pub mod kit;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod aside_tests;
#[cfg(test)]
mod piece_tests;
#[cfg(test)]
mod parts_tests;
#[cfg(test)]
mod copy_tests;
#[cfg(test)]
mod write_new_tests;
#[cfg(test)]
mod disk_failure_tests;
#[cfg(all(test, windows))]
mod windows_hold_tests;
#[cfg(all(test, windows))]
mod disk_failure_windows_tests;
#[cfg(test)]
mod odd_names_tests;
#[cfg(all(test, windows))]
mod windows_retry_tests;
#[cfg(windows)]
mod held_pieces;
mod private;
pub use private::{append_private, fresh_private_folder, make_private_folders};
// Only the window's editor door, the pictures of banners and the tests ask it: the headless server makes its folders through `peer::private_folder`.
pub use private::private_folder;

/// Who may use a file that is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// What `std::fs::write` gives a new file: 0666 less the mask of the process.
    Usual,
    /// These bits exactly, whatever the mask of the process takes off.
    Exact(u32),
}

/// The person alone, from the first byte (0600 on a Mac and a Linux computer; Windows has no mode of this kind, no access list is set, and the file has the one that its folder passes on).
pub const PRIVATE: Mode = Mode::Exact(0o600);

/// The most links followed by hand, which is what the system itself allows in a path (a ring of them is an error, not a wait).
const MOST_LINKS: usize = 32;

/// The file that `path` stands for: what it points at when it is a link (and what that points at, for as long as there are links),
/// and the path itself when it is not a link or is not there. A link to nowhere stands for the place it points at, so that a write
/// makes the file there and the link is the way to it again; a ring of links is an error.
pub fn resolved(path: &Path) -> Result<PathBuf> {
    if let Ok(real) = crate::os_fs::canonicalize(path) {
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
    Err(if cfg!(unix) { Error::from_raw_os_error(libc::ELOOP) } else { Error::other("too many levels of symbolic links") })
}

/// A failure that the code finds for itself in a path, told by the number that a Unix gives it (`EISDIR`, `ENOTDIR`, `ENOENT`). Windows reads
/// the same number as a failure of its own (21 is `the device is not ready`, 20 is `the device cannot be found`), so there the error says
/// its kind instead, which `io_words` has the words for on every system.
fn found(unix_code: i32, kind: ErrorKind) -> Error {
    if cfg!(unix) { Error::from_raw_os_error(unix_code) } else { Error::from(kind) }
}

/// Writes `bytes` as the whole of the file at `path`, or leaves the file as it was: the new file is made beside the one that `path`
/// stands for (`resolved`), is on the disk when it takes its place, and takes it by a rename. A folder that is missing is made for the
/// person alone (0700) on a Mac and a Linux computer; on Windows no access list is set on it, and it has the one that the folder above it passes on (the account's own
/// folders, where Cursio keeps its data, keep other accounts out, and administrators and the system can enter). A folder where the file should be is an error and nothing is made.
pub fn write(path: &Path, bytes: &[u8], mode: Mode) -> Result<()> {
    put(path, mode, true, |file| file.write_all(bytes))
}

/// The same, but it does not wait for the disk: a power cut may leave the file empty or as it was before. For a file that is written
/// on the window's own thread or many times a second, or that is made again by whatever comes next. On Windows it does not wait for a
/// program that holds the file either: it tries the rename for a few milliseconds and says that it could not (`os_fs::rename_over_quick`).
pub fn write_quick(path: &Path, bytes: &[u8], mode: Mode) -> Result<()> {
    put(path, mode, false, |file| file.write_all(bytes))
}

/// `write_quick` for a file that is made of parts: `fill` is given the new file and puts the parts into it one after another, and the file takes its place only when `fill` has put in
/// the last. The whole is never held in memory at once, which is the point where it is tens of megabytes (the rows of a long Thread are written a stretch at a time). A `fill` that fails
/// leaves the file at `path` as it was and nothing beside it.
pub fn write_quick_in_parts(path: &Path, mode: Mode, fill: impl FnOnce(&mut dyn std::io::Write) -> Result<()>) -> Result<()> {
    put(path, mode, false, |file| fill(file))
}

/// `write` for a file of a person's that was read a moment ago: `still` is asked with the file's real place after the new file is whole and on the disk, and before it takes its place, and
/// the error that it gives stops the write with the file as it was and nothing beside it. What the person's file is now is the caller's to look at in `still`; nothing here can tell that
/// another program wrote it in the instants after. A folder that is missing is NOT made: a file whose folder was taken away is not written again into a new one.
pub fn write_checked(path: &Path, bytes: &[u8], mode: Mode, still: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
    let _timed = Timed::start(path);
    let target = resolved(path)?;
    if target.is_dir() {
        return Err(found(libc::EISDIR, ErrorKind::IsADirectory));
    }
    let folder = target.parent().filter(|folder| !folder.as_os_str().is_empty()).unwrap_or(Path::new("."));
    if !folder.is_dir() {
        return Err(found(libc::ENOENT, ErrorKind::NotFound));
    }
    clean_after_crashes(&target);
    let staging = staging_beside(&target);
    let written = stage(&staging, mode, true, |file| file.write_all(bytes)).and_then(|()| still(&target)).and_then(|()| take_place(&staging, &target, true));
    if written.is_err() {
        take_away(&staging);
    }
    written
}

/// `write_quick` for one of a great many files that are made one after another in a folder of Cursio's own that holds nothing of a person's (the filed outputs of a long Thread). It does not
/// look through the folder for the pieces that a crash left of THIS file (`clean_after_crashes`): that is a visit of every name in the folder at the first write of each file, and a Thread
/// of twenty thousand rows that files six hundred outputs at its first open visited some two hundred thousand names. The caller takes the pieces of dead writers away in one look at the
/// folder (`is_dead_piece`), and a piece is never a file that anyone reads.
pub fn write_quick_in_swept_folder(path: &Path, bytes: &[u8], mode: Mode) -> Result<()> {
    put_looking(path, mode, false, false, |file| file.write_all(bytes))
}

/// Makes the file at `path` from `bytes` when nothing is there, and says whether this made it (`false`: something is there already, and it is not touched). The bytes are written
/// as a piece beside the path first (`staging_beside`), and the piece is then linked to the path in one step, which the system refuses where anything is at the path (a file, a link,
/// a link to nowhere, a folder). So the file is there whole or not at all: a process that is killed, or a disk that fills, in the middle of writing it leaves no file that is empty or
/// begun (what `create_new` and then `write_all` leave, which the next start reads as a settings file with nothing in it), and two Cursios that start in the same moment make it once.
/// Only the one that made it waits for the disk, and after the link: a piece that loses the race is taken away unflushed, so a start of many costs one flush and not one for each.
/// A disk that cannot link a file (some network shares) is given what there was before: the file is made by its name and then written, and taken away again if the writing fails.
/// A folder that is missing is made as `write` makes it.
pub fn write_new(path: &Path, bytes: &[u8], mode: Mode) -> Result<bool> {
    // What is at the path is not made over, and finding that out costs no piece on the disk.
    if std::fs::symlink_metadata(path).is_ok() {
        return Ok(false);
    }
    let folder = path.parent().filter(|folder| !folder.as_os_str().is_empty()).unwrap_or(Path::new("."));
    make_folder(folder)?;
    clean_after_crashes(path);
    let staging = staging_beside(path);
    let linked = stage(&staging, mode, false, |file| file.write_all(bytes)).map(|()| std::fs::hard_link(&staging, path));
    take_away(&staging);
    match linked? {
        Ok(()) => {
            // The file is whole in the cache of the system whatever happens to this process; the flush is for a power cut, and a disk that will not do it for a file that is
            // there already is no reason to say that the file was not made.
            let _ = OpenOptions::new().write(true).open(path).and_then(|file| wait_for_disk(&file));
            Ok(true)
        }
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(false),
        Err(_) => create_by_name(path, bytes, mode),
    }
}

/// The file made by its name, which a disk that cannot link has no other way to do: it is made with `create_new`, so what is there is never written into, and what
/// could not be written whole is taken away again.
fn create_by_name(path: &Path, bytes: &[u8], mode: Mode) -> Result<bool> {
    let mut file = match new_file(path, mode) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::AlreadyExists => return Ok(false),
        Err(error) => return Err(error),
    };
    let written = file.write_all(bytes).and_then(|()| wait_for_disk(&file));
    drop(file);
    if written.is_err() {
        let _ = std::fs::remove_file(path);
    }
    written.map(|()| true)
}

/// The copy of a file that is kept at `copy` before `file` is replaced or taken away. `bytes` is what `file` holds, as the caller read
/// it (and found still there: the copy is of these, not of what a second read would say). The copy has the mode that `file` has (what a
/// link at `file` points at has) from its first byte, as the file may hold a token and a copy made with the usual mode is readable by
/// others for as long as the writing takes. It is made by `write`, not `write_quick`, so it is whole or not at all AND on the disk when
/// this returns: it is the one whole copy of what the person had, the step that follows is what takes the file away, and a copy that a
/// crash cut short would stand for the file for good, or a power cut after that step would leave no whole copy of it. The wait (a flush,
/// tens of milliseconds) is once for a change that a person asked for. A copy that is there from an earlier change is replaced by the
/// whole new one, a link at `copy` stays a link, and a file that is not there is an error with nothing made.
pub fn keep_copy(file: &Path, copy: &Path, bytes: &[u8]) -> Result<()> {
    let mode = std::fs::metadata(file)?.permissions().mode() & 0o7777;
    // The only mode that a Windows file has is its read-only mark, and a copy that carries it is refused by the rename of the next copy for
    // as long as it is there (a Unix puts a file over a read-only one): the copy is the file's bytes, and the owner may write it.
    #[cfg(windows)]
    let mode = mode | 0o200;
    write(copy, bytes, Mode::Exact(mode))
}

/// What `edit` makes of the text of a file that was saved with CRLF at every line end (Notepad does), with CRLF at every line end still.
/// `edit` is given the text with LF, which is how `toml_edit` prints a line end whatever it read, and what it returns has CRLF put
/// back: without it a change of one line turns every line end of the person's file into another kind. Text with LF only is given as
/// it is, and so is text that has both kinds (there is no one kind to keep).
pub fn edit_keeping_line_ends<E>(text: &str, edit: impl FnOnce(&str) -> std::result::Result<String, E>) -> std::result::Result<String, E> {
    let crlf = text.matches("\r\n").count();
    if crlf == 0 || crlf != text.matches('\n').count() {
        return edit(text);
    }
    edit(&text.replace("\r\n", "\n")).map(|after| after.replace('\n', "\r\n"))
}

/// `fill` puts what the file is to hold into the new file, which is not at `path` until it has all of it: a copy of a big file is
/// streamed in, never read into memory first.
fn put(path: &Path, mode: Mode, to_disk: bool, fill: impl FnOnce(&mut File) -> Result<()>) -> Result<()> {
    put_looking(path, mode, to_disk, true, fill)
}

/// `put`, with the look through the folder for the pieces of this file that a crash left (`clean_after_crashes`) made or left to the caller (`write_quick_in_swept_folder`).
fn put_looking(path: &Path, mode: Mode, to_disk: bool, look_for_pieces: bool, fill: impl FnOnce(&mut File) -> Result<()>) -> Result<()> {
    let _timed = Timed::start(path);
    let target = resolved(path)?;
    if target.is_dir() {
        return Err(found(libc::EISDIR, ErrorKind::IsADirectory));
    }
    let folder = target.parent().filter(|folder| !folder.as_os_str().is_empty()).unwrap_or(Path::new("."));
    make_folder(folder)?;
    if look_for_pieces {
        clean_after_crashes(&target);
    }
    let staging = staging_beside(&target);
    let written = stage(&staging, mode, to_disk, fill).and_then(|()| take_place(&staging, &target, to_disk));
    if written.is_err() {
        take_away(&staging);
    }
    written
}

/// Takes away the piece of a write that did not go through: the one of this module's writers, and the one that a writer makes for itself (`staging_beside`). A
/// Windows does not let a program take a file away while another one holds it (a virus scanner that is looking at the new file): the piece is then kept for the
/// next write of the process to ask for again (`clean_after_crashes`, which every writer calls first, asks), and is not left in the folder for as long as the
/// process runs. Only a piece that no write will name again: a file that a later write goes by (a copy kept beside a file) is not for this.
pub fn take_away(piece: &Path) {
    #[cfg(windows)]
    held_pieces::take_away(piece);
    #[cfg(not(windows))]
    let _ = std::fs::remove_file(piece);
}

/// What hears each write that `put` makes, on the thread that made it: the path and how long the write took. The window's own thread is
/// where a slow write costs a person a key, and the scripted bench sets a listener to count and time the writes made there (`bench keys`);
/// nothing in the app sets one, and a write then reads one flag.
static HEARD_BY: OnceLock<fn(&Path, Duration)> = OnceLock::new();

/// Sets what hears the writes, once: a second ask is ignored.
#[allow(dead_code)]
pub fn hear_writes(listener: fn(&Path, Duration)) {
    let _ = HEARD_BY.set(listener);
}

/// Times a write until it is dropped, and tells the listener when there is one.
struct Timed<'a>(&'a Path, Option<Instant>);

impl<'a> Timed<'a> {
    fn start(path: &'a Path) -> Self {
        Timed(path, HEARD_BY.get().map(|_| Instant::now()))
    }
}

impl Drop for Timed<'_> {
    fn drop(&mut self) {
        if let (Some(began), Some(listen)) = (self.1, HEARD_BY.get()) {
            listen(self.0, began.elapsed());
        }
    }
}

/// The folder of a file, made for the person alone with the folders above it where they are not there (see `folder_cause`).
fn make_folder(folder: &Path) -> Result<()> {
    let create = || DirBuilder::new().recursive(true).mode(0o700).create(folder);
    #[cfg(unix)]
    let made = create();
    // Two writers that make the same folder at the same moment: Windows tells the one that is a moment late `access denied` while the
    // other is still making it, and the folder is there a moment after, which is all that either asked for.
    #[cfg(windows)]
    let made = {
        let mut made = create();
        for _ in 0..40 {
            if !matches!(&made, Err(error) if error.kind() == ErrorKind::PermissionDenied) {
                break;
            }
            if folder.is_dir() {
                made = Ok(());
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
            made = create();
        }
        made
    };
    made.map_err(|error| folder_cause(folder, error))
}

/// What a folder that could not be made is told as. A path that is there and is not a folder is told as that: the system's own words
/// for it (`mkdir` of a file's name) are `it is there already`, which is the matter the other way round, and the person would look for
/// a file that is not wanted. A link that leads nowhere is not there. Any other failure is as it was. For every writer that makes the
/// folder of a file with `create_dir_all` and tells the person why it could not.
pub fn folder_cause(folder: &Path, error: Error) -> Error {
    if error.kind() != ErrorKind::AlreadyExists {
        return error;
    }
    // The first part of the path that is there at all (`mkdir` said so) is a file, or a link to nothing.
    let stuck = folder.ancestors().find(|at| std::fs::symlink_metadata(at).is_ok()).unwrap_or(folder);
    if std::fs::metadata(stuck).is_err() { found(libc::ENOENT, ErrorKind::NotFound) } else { found(libc::ENOTDIR, ErrorKind::NotADirectory) }
}

/// The rename that puts the new file where the old one is. A test makes it fail with the error of a system call (`kit::RENAME_FAILS`:
/// `EXDEV`, which a rename beside the file cannot meet on a disk of this Mac but a union or a network file system gives). A write that waits
/// for the disk also waits, on Windows, for a program that holds the file to let go (`rename_over`, a second); one that does not wait
/// for the disk is asked on the window's own thread and does not wait for that either (`rename_over_quick`).
fn take_place(staging: &Path, target: &Path, to_disk: bool) -> Result<()> {
    #[cfg(any(test, test_support))]
    if let Some(code) = kit::RENAME_FAILS.with(Cell::take) {
        return Err(Error::from_raw_os_error(code));
    }
    if to_disk { crate::os_fs::rename_over(staging, target) } else { crate::os_fs::rename_over_quick(staging, target) }
}

/// The longest name that a file has on the disks that Cursio meets (APFS and ext4 both give 255 bytes).
const NAME_MAX: usize = 255;

/// A name of its own beside `target` for each write (the process and the write in it): two windows, or a window and a command, that
/// write the same file at the same moment would share a name that both write and one puts in place, the other failing. A name of a
/// file that is already too long for the piece to carry its own is cut at a whole letter (`piece_stem`): the piece is only ever
/// renamed, and the file that a person named with 250 letters is written as a file of 20 letters is.
pub fn staging_beside(target: &Path) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let file = target.file_name().unwrap_or_default();
    let suffix = piece_suffix(std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
    let mut name = match file.to_str() {
        Some(text) => std::ffi::OsString::from(piece_stem(text, suffix.len())),
        None => file.to_os_string(),
    };
    name.push(suffix);
    target.with_file_name(name)
}

/// The head of a file's name that the name of its piece keeps: all of it where the piece's name fits (`suffix_len` more bytes), and
/// else as many whole letters as leave room for them. A name cut in the middle of a letter is no name for APFS.
pub fn piece_stem(file: &str, suffix_len: usize) -> &str {
    let room = NAME_MAX.saturating_sub(suffix_len);
    if file.len() <= room {
        return file;
    }
    let mut end = room;
    while !file.is_char_boundary(end) {
        end -= 1;
    }
    &file[..end]
}

/// What a write adds to the name of its file for the piece that it makes first: a dot, the number of the process, a dash, the piece's
/// number in that process, and `.part`.
fn piece_suffix(process: u32, n: u64) -> String {
    format!(".{process}-{n}.part")
}

/// A piece's name taken apart: what it keeps of its file's name, and the number of the process that made it. None for a name that
/// is not what `piece_suffix` makes after a name (`ending` is `.part` for the writers of this module; the state's own writer says
/// `.tmp`, which has the same two numbers).
fn split_piece<'a>(name: &'a str, ending: &str) -> Option<(&'a str, &'a str)> {
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    let (rest, n) = name.strip_suffix(ending)?.rsplit_once('-')?;
    let (stem, process) = rest.rsplit_once('.')?;
    (digits(process) && digits(n) && !stem.is_empty()).then_some((stem, process))
}

/// Whether `name` is the name of a piece that a write of the file called `file` made, and that a crash may have left: the file's name
/// (or its head, where the name is too long for a piece to carry it: `piece_stem`) and then what `piece_suffix` makes of two numbers,
/// and nothing else. Whatever cleans up after a crash (`scrollsave::prune`) names no more than this.
pub fn is_piece_of(name: &str, file: &str) -> bool {
    !file.is_empty() && split_piece(name, ".part").is_some_and(|(stem, _)| stem == piece_stem(file, name.len() - stem.len()))
}

/// What a crash leaves: the piece of a write that was cut off with its process (`kill -9`, a power cut). The piece's name has the number
/// of a process that nothing carries now, so no write that comes makes the same name and nothing would ever take it away, and each
/// crash is a piece for good. The first write of a file in each process looks through its folder once (at most `LOOK_AT` names, so
/// that a folder of thousands of files does not cost the window's thread more than a few milliseconds) and takes away the pieces of
/// THAT file that belong to processes that are gone: the ones of this process, and of any that still runs (a second window writes
/// now), stay. Only the file's own pieces, and not every name of the shape in the folder: the folder may be a person's own (a hunk
/// that is taken back is written into their project), and a file of theirs that looks like a piece (`report.2019-12.tmp`) is theirs.
/// What a person reads is never a piece: no reader names one. `.tmp` is the ending of the state's own writer, which names its pieces
/// the same way. Every write of a file begins here, so this is also where the pieces that an earlier write of THIS process could not take
/// away, because a program held them, are asked for again (Windows alone: `held_pieces`).
pub fn clean_after_crashes(target: &Path) {
    use std::collections::BTreeSet;
    use std::sync::Mutex;
    const LOOK_AT: usize = 5_000;
    static LOOKED_AT: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());
    #[cfg(windows)]
    held_pieces::again();
    let Some(file) = target.file_name().and_then(|name| name.to_str()) else { return };
    let folder = target.parent().filter(|folder| !folder.as_os_str().is_empty()).unwrap_or(Path::new("."));
    // By the plain spelling of the path: a file that is not there yet is told as it was written, and once it is there as its real place, which
    // Windows says as `\\?\C:\...`; they are one file and its folder is looked through once.
    let first = LOOKED_AT.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).insert(crate::os_fs::plain(target));
    if !first {
        return;
    }
    #[cfg(any(test, test_support))]
    kit::note_look();
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.flatten().take(LOOK_AT) {
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else { continue };
        let Some((stem, process)) = split_piece(&name, ".part").or_else(|| split_piece(&name, ".tmp")) else { continue };
        if stem == piece_stem(file, name.len() - stem.len()) && process.parse::<u32>().is_ok_and(|process| process != std::process::id() && !is_running(process)) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Whether `name` is what a write of one of Cursio's own files left when its process was killed: `NAME.<process>-<n>.part` (what `piece_suffix` makes), where `is_of_ours` says that `NAME` is a
/// file of the folder and the process is gone. The pieces of this process and of any that still runs stay, and so does a name of a person's that only has the shape of one. It is for a folder
/// that is looked through once for all of its files (`write_quick_in_swept_folder`), where `clean_after_crashes` would look through it again for each file.
pub fn is_dead_piece(name: &str, is_of_ours: impl Fn(&str) -> bool) -> bool {
    split_piece(name, ".part")
        .is_some_and(|(stem, process)| is_of_ours(stem) && process.parse::<u32>().is_ok_and(|process| process != std::process::id() && !is_running(process)))
}

/// What a crash leaves of a writer that names its pieces itself, beside the files of a person's folder (the piece that an Undo makes before it moves it into place, the part of a file that is fetched from
/// another computer): the pieces whose names are `start`, the number of a process and, for a piece that has one, a dash and the piece's own number, where that process is gone. The ones of this process,
/// and of any that still runs (a second window works now), stay, and so does a file of the person's whose name only begins the same way (`start` and a word). On Windows the letters of the file's name
/// are read in any case, as the disk reads them (`after_start`): the part of `Report.pdf` that a try left is the part of `report.pdf` for the next try. At most `LOOK_AT` names are looked at,
/// so that a folder of thousands of files costs the window's thread no more than a few milliseconds.
pub fn clear_pieces_of_dead(folder: &Path, start: &str) {
    const LOOK_AT: usize = 5_000;
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.flatten().take(LOOK_AT) {
        let Some(rest) = entry.file_name().to_str().and_then(|name| after_start(name, start)).map(str::to_owned) else { continue };
        let (process, piece) = rest.split_once('-').map_or((rest.as_str(), None), |(process, piece)| (process, Some(piece)));
        if digits(process) && piece.is_none_or(digits) && process.parse::<u32>().is_ok_and(|process| process != std::process::id() && !is_running(process)) {
            let _ = crate::os_fs::remove_link(&entry.path());
        }
    }
}

/// What follows `start` at the front of `name`, and None where `name` does not begin with it. On a Unix the letters must be the same; on Windows a name is the same name in every case of its letters
/// (`.Data.bin.cursio-part-` and `.data.bin.cursio-part-` begin the parts of one file), and the front is read as `os_fs::place_key` reads a place: letter by letter, by the small form of each. A capital may
/// take more bytes than its small letter, or two letters of it, so the front is walked and ends where the letters of `start` are all met, and not at the length of `start`.
fn after_start<'a>(name: &'a str, start: &str) -> Option<&'a str> {
    if !cfg!(windows) {
        return name.strip_prefix(start);
    }
    let mut wanted = start.chars().flat_map(char::to_lowercase).peekable();
    let mut letters = name.char_indices();
    while wanted.peek().is_some() {
        let (_, letter) = letters.next()?;
        for small in letter.to_lowercase() {
            if wanted.next() != Some(small) {
                return None;
            }
        }
    }
    Some(letters.next().map_or("", |(at, _)| &name[at..]))
}

/// Whether a process of that number is there (it may be another account's: that is there too). A number that no process has is one.
pub fn is_running(process: u32) -> bool {
    let Some(process) = i32::try_from(process).ok().filter(|process| *process > 0) else { return true };
    // A process that cannot be asked after is taken to be there, so that what it left is not taken from it.
    crate::os_process::seen(process) != Some(false)
}

/// The new file, with its bytes and its mode from the first moment (one made with the usual mode and changed after is readable by
/// others for as long as the writing takes). What an earlier process with this number left at the name is taken away, not written into.
fn stage(staging: &Path, mode: Mode, to_disk: bool, fill: impl FnOnce(&mut File) -> Result<()>) -> Result<()> {
    let _ = std::fs::remove_file(staging);
    let mut file = new_file(staging, mode)?;
    fill(&mut file)?;
    #[cfg(any(test, test_support))]
    kit::cut_here(&mut file)?;
    if to_disk {
        wait_for_disk(&file)?;
    }
    Ok(())
}

/// A file that was not there, made with its mode from the first moment. One that is there is an error and is not touched.
fn new_file(path: &Path, mode: Mode) -> Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    if let Mode::Exact(bits) = mode {
        options.mode(bits);
    }
    let file = options.open(path)?;
    if let Mode::Exact(bits) = mode {
        // The mask of the process takes bits off the mode that a file is made with; the bits that were asked for are what this one has.
        crate::os_fs::set_file_mode(&file, bits)?;
    }
    Ok(file)
}

/// Waits until the disk has what the file holds, and counts the wait in a test (`kit::SYNCED`).
fn wait_for_disk(file: &File) -> Result<()> {
    #[cfg(any(test, test_support))]
    kit::SYNCED.with(|count| count.set(count.get() + 1));
    file.sync_all()
}

/// How a file that cannot be read is kept beside itself (`set_aside`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aside {
    /// One copy, `NAME.bad`. A later file that cannot be read takes its place, whole or not at all: there is never a pile, and the copy
    /// that is there is lost only to one that is whole.
    Copy,
    /// The same, with the file itself put in the place of the copy, which costs nothing whatever its size and leaves its path free for
    /// the next start. A link is never moved: it stays, and so does the file it points at, which may be the person's own in a
    /// repository of their dotfiles, so what is in it is copied.
    Move,
    /// Up to `copies` copies, `NAME.bad`, `NAME.bad.1`, `NAME.bad.2` and on, and at most `bytes` of a file in each: none is written
    /// over another, and when every place is taken nothing is kept and that is an error.
    Each { copies: usize, bytes: u64 },
}

/// Keeps a file that could not be read beside itself, before a write takes its place, and says where in the log (standard error). The
/// copy is for the person alone from its first byte (what is in the file may be a token or the names of their sessions, whoever could
/// read the file), and is on the disk when this returns, as `write` does it: it is the one whole copy of what the file held, and the
/// write that follows takes the file's place. The file's own mode and folder are untouched. Gives the place of the copy.
pub fn set_aside(path: &Path, how: Aside) -> Result<PathBuf> {
    let kept = keep_aside(path, how);
    eprintln!("{}", told(path, &kept));
    kept
}

/// The line for the log: the file that could not be read and where it is kept, or why it could not be kept, in the error's own words.
fn told(path: &Path, kept: &Result<PathBuf>) -> String {
    match kept {
        Ok(copy) => format!("cursio: {} could not be read; it is kept as {}", path.display(), copy.display()),
        Err(error) => format!("cursio: {} could not be read, and could not be kept ({})", path.display(), crate::io_words::why(error)),
    }
}

fn keep_aside(path: &Path, how: Aside) -> Result<PathBuf> {
    match how {
        Aside::Move if !std::fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink()) => {
            let place = copy_name(path, 0);
            // A rename takes the place of the copy that is there in one step; where it cannot (another disk, a folder at the name),
            // the copy below says why.
            std::fs::rename(path, &place).map(|()| place).or_else(|_| copy_over(path))
        }
        Aside::Copy | Aside::Move => copy_over(path),
        Aside::Each { copies, bytes } => copy_each(path, copies, bytes),
    }
}

/// `NAME.bad` for the first copy of `path`, then `NAME.bad.1`, `NAME.bad.2` and on, in the folder of `path` itself (not of what a link
/// there points at).
fn copy_name(path: &Path, n: usize) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(if n == 0 { ".bad".to_string() } else { format!(".bad.{n}") });
    path.with_file_name(name)
}

/// The one copy, written as a file of its own and put in place by a rename, so that the copy that is there is lost only to a whole one.
fn copy_over(path: &Path) -> Result<PathBuf> {
    let mut from = File::open(path)?;
    let place = copy_name(path, 0);
    put(&place, PRIVATE, true, |to| std::io::copy(&mut from, to).map(drop))?;
    Ok(place)
}

/// The first place that is free, up to `copies`. A place is taken with `create_new`, so a copy that is there (or that another window
/// is making now) is never written over; a copy that fails half way is taken away again.
fn copy_each(path: &Path, copies: usize, bytes: u64) -> Result<PathBuf> {
    for n in 0..copies {
        let place = copy_name(path, n);
        let made = File::open(path).and_then(|from| {
            let mut to = new_file(&place, PRIVATE)?;
            std::io::copy(&mut from.take(bytes), &mut to).and_then(|_| wait_for_disk(&to)).inspect_err(|_| {
                let _ = std::fs::remove_file(&place);
            })
        });
        match made {
            Ok(()) => return Ok(place),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(Error::other(format!("{copies} copies of files that were not read are in the folder already: move them away")))
}

/// A table of JSON that Cursio reads as a `T` and writes whole: one that is there and is not a `T` (a crash cut it, a hand edit, another
/// shape of file) is read as an empty table, and the save that comes next would take it away with whatever it held, so it is kept as
/// `NAME.bad` first (`Aside::Copy`, a copy that is there is replaced). A file that is not there, or has nothing in it, or reads, has
/// nothing to keep.
pub fn keep_what_cannot_be_read<T: serde::de::DeserializeOwned>(path: &Path) {
    let Ok(bytes) = std::fs::read(path) else { return };
    if bytes.iter().all(u8::is_ascii_whitespace) || serde_json::from_slice::<T>(&bytes).is_ok() {
        return;
    }
    let _ = set_aside(path, Aside::Copy);
}
