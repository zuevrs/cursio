//! The bytes of a Kitty picture that a program names by a file (`t=f`, and `t=t` for one that the terminal removes once it has read it)
//! or by a name of shared memory (`t=s`, build102) instead of sending them (`fix150`, b461). The name comes from the program in the pane, so
//! only what the protocol lets a terminal take is read: a regular file, not under `/proc`, `/sys` or `/dev` (but `/dev/shm`, where a program
//! on Linux puts such a file), and no more than the store keeps; of shared memory, an object that is opened for reading only and no more
//! than the store keeps of it. The window reads it, so it is only asked of a pane whose program runs on this computer and that the person can
//! see (`ImageStore`).

use super::MAX_BYTES;
use std::io::{Read as _, Seek as _, SeekFrom};
#[cfg(unix)]
use std::os::fd::{AsRawFd as _, FromRawFd as _};
#[cfg(unix)]
use crate::os_fs::FileTypeExt as _;
use crate::os_fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};

/// What a program must put in the name of a file that it wants the terminal to remove (`t=t`), as the protocol says: with the rule that
/// the file lies in a folder of temporary files, a program cannot have the terminal remove a file of the person's.
const MADE_FOR_THE_TERMINAL: &str = "tty-graphics-protocol";

/// A file as it was read.
#[derive(Debug)]
pub struct Taken {
    pub bytes: Vec<u8>,
    /// Where it lay, after the links in its name were followed.
    pub path: PathBuf,
}

/// Reads the file that `name` (the bytes a program sent, which are text) names, from `offset` for `size` bytes, or to its end. What is
/// refused says why, in words that go after a colon.
pub fn read(name: &[u8], offset: u64, size: Option<u64>) -> Result<Taken, String> {
    let name = std::str::from_utf8(name).map_err(|_| "the name of the file is not text".to_string())?;
    let path = Path::new(name);
    if name.is_empty() || !path.is_absolute() {
        return Err("the name of the file is not a whole path".into());
    }
    // Where the name leads, links followed: a link in a quiet folder to `/dev/zero` is `/dev/zero`.
    let path = crate::os_fs::canonical(path).map_err(|error| unreadable(&error))?;
    if in_the_system(&path) {
        return Err("a file of the system folders (/proc, /sys, /dev) is not read".into());
    }
    // A pipe that nobody writes to would hold an open for ever, and a device is read for ever: the file is opened without waiting and
    // looked at once it is open, so that it is the thing that was looked at and not what the name has led to since.
    let mut file = std::fs::OpenOptions::new().read(true).custom_flags(crate::os_fs::O_NONBLOCK).open(&path).map_err(|error| unreadable(&error))?;
    let meta = file.metadata().map_err(|error| unreadable(&error))?;
    if !meta.is_file() {
        return Err("it is not a regular file".into());
    }
    let start = offset.min(meta.len());
    let wanted = size.unwrap_or(u64::MAX).min(meta.len() - start);
    if wanted > MAX_BYTES as u64 {
        return Err("the file is larger than a terminal keeps".into());
    }
    file.seek(SeekFrom::Start(start)).map_err(|error| unreadable(&error))?;
    let mut bytes = Vec::with_capacity(wanted as usize);
    file.take(wanted).read_to_end(&mut bytes).map_err(|error| unreadable(&error))?;
    Ok(Taken { bytes, path })
}

fn unreadable(error: &std::io::Error) -> String {
    format!("the file cannot be read: {}", crate::io_words::why(error))
}

/// Whether `path` (whole, links followed) lies where a terminal does not read from: the folders that the system makes up as they are asked.
fn in_the_system(path: &Path) -> bool {
    path.starts_with("/proc") || path.starts_with("/sys") || (path.starts_with("/dev") && !path.starts_with("/dev/shm"))
}

/// Removes a file that was read with `t=t`, if it is one that the program gave to the terminal to remove: its name says it was made for
/// the terminal and it lies in a folder of temporary files (this process's, `/tmp`, or `/dev/shm`). `path` is where `read` found it.
/// Whether it was removed.
pub fn remove_if_made_for_the_terminal(path: &Path) -> bool {
    let named = path.file_name().and_then(|name| name.to_str()).is_some_and(|name| name.contains(MADE_FOR_THE_TERMINAL));
    let temporary = [std::env::temp_dir(), PathBuf::from("/tmp"), PathBuf::from("/dev/shm")]
        .iter()
        .filter_map(|folder| crate::os_fs::canonical(folder).ok())
        .any(|folder| path.starts_with(folder));
    named && temporary && std::fs::remove_file(path).is_ok()
}

/// The longest name of shared memory that is looked at. A system has a limit of its own (macOS: 31 bytes), and its refusal is the one that is
/// said; this one only keeps a name that is a page of text from being handed on.
#[cfg(unix)]
const SHARED_NAME_MOST: usize = 255;

/// Reads the object of POSIX shared memory that `name` (the bytes a program sent, which are text) names, from `offset` for `size` bytes, or to its
/// end. What is refused says why, in words that go after a colon.
///
/// The object is opened for reading only (`O_RDONLY`: the terminal never writes into what a program made, and an object that the program did not
/// allow to be read is not read), looked at once it is open (it must be the size that a terminal keeps, and no folder, pipe, socket or device
/// can be one: `shm_open` leads only into the namespace of shared memory, and a name with a slash after the first is no name), and copied out of a
/// read-only mapping of just the bytes that are wanted (macOS cannot `read` shared memory). A program that makes an object smaller while it is
/// copied would make the copy fail with a bus error on a system that lets it, and macOS does not: an object there is given its size once. As the
/// protocol says, the object goes (`shm_unlink`) once it has been opened, whatever was found in it: the program gave it to the terminal.
#[cfg(unix)]
pub fn read_shared(name: &[u8], offset: u64, size: Option<u64>) -> Result<Vec<u8>, String> {
    let name = std::str::from_utf8(name).map_err(|_| "the name of the shared memory is not text".to_string())?;
    let bare = name.strip_prefix('/').unwrap_or(name);
    if bare.is_empty() || bare.contains('/') || name.len() > SHARED_NAME_MOST {
        return Err("the name of the shared memory is not a name".into());
    }
    let named = std::ffi::CString::new(format!("/{bare}")).map_err(|_| "the name of the shared memory has a zero in it".to_string())?;
    // SAFETY: `named` is a valid, nul-terminated name for the length of the call; `shm_open` makes no object, as there is no `O_CREAT`.
    let fd = unsafe { libc::shm_open(named.as_ptr(), libc::O_RDONLY, 0) };
    if fd < 0 {
        return Err(format!("the shared memory cannot be read: {}", crate::io_words::why(&std::io::Error::last_os_error())));
    }
    // SAFETY: `fd` is a descriptor that `shm_open` has just given, which nothing else holds: the `File` owns it and closes it.
    let object = unsafe { std::fs::File::from_raw_fd(fd) };
    let bytes = take_shared(&object, offset, size);
    // SAFETY: the same valid name; this takes the name away and leaves what is open as it is.
    unsafe { libc::shm_unlink(named.as_ptr()) };
    bytes
}

/// On Windows the protocol's `t=s` names a file mapping that has a name (`OpenFileMapping`), which the standard library does not wrap and which
/// is the work of a later milestone: until then a picture that a program sends by shared memory is refused, in words, as one that the pane
/// cannot be given, and the program is left to send it directly.
#[cfg(windows)]
pub fn read_shared(name: &[u8], offset: u64, size: Option<u64>) -> Result<Vec<u8>, String> {
    let _ = (name, offset, size);
    Err(crate::io_words::why(&crate::os_pty::not_yet("a picture sent by shared memory")))
}

/// What `read_shared` copies out of an object that is open: the checks of its kind and size, then the bytes.
#[cfg(unix)]
fn take_shared(object: &std::fs::File, offset: u64, size: Option<u64>) -> Result<Vec<u8>, String> {
    let meta = object.metadata().map_err(|error| format!("the shared memory cannot be read: {}", crate::io_words::why(&error)))?;
    let kind = meta.file_type();
    // Shared memory is a regular file on Linux and has no type of its own on macOS: what it never is, is any of these.
    if kind.is_dir() || kind.is_symlink() || kind.is_fifo() || kind.is_socket() || kind.is_char_device() || kind.is_block_device() {
        return Err("it is not shared memory".into());
    }
    let length = meta.len();
    let start = offset.min(length);
    let wanted = size.unwrap_or(u64::MAX).min(length - start);
    if wanted > MAX_BYTES as u64 {
        return Err("the shared memory is larger than a terminal keeps".into());
    }
    if wanted == 0 {
        return Ok(Vec::new());
    }
    copy_from_mapping(object, start, wanted as usize)
}

/// `wanted` bytes of `object` from `start`, copied out of a read-only mapping that is let go of before the call ends. `start + wanted` is within
/// the length of the object (`take_shared` looked), and no more than a page and `MAX_BYTES` is mapped.
#[cfg(unix)]
fn copy_from_mapping(object: &std::fs::File, start: u64, wanted: usize) -> Result<Vec<u8>, String> {
    // SAFETY: `sysconf` reads a constant of the system.
    let page = (unsafe { libc::sysconf(libc::_SC_PAGESIZE) }).max(4096) as u64;
    // A mapping starts at a whole page; what lies before the picture in that page is mapped and not copied.
    let from = start - start % page;
    let before = (start - from) as usize;
    let length = before.checked_add(wanted).ok_or_else(|| "the shared memory is larger than a terminal keeps".to_string())?;
    // SAFETY: a read-only shared mapping, of `length` bytes from `from`, of an object that is open and holds at least that much; it is not
    // written to, nothing keeps a reference into it past the `munmap` below, and the bytes are copied out and owned.
    let at = unsafe { libc::mmap(std::ptr::null_mut(), length, libc::PROT_READ, libc::MAP_SHARED, object.as_raw_fd(), from as libc::off_t) };
    if at == libc::MAP_FAILED {
        return Err(format!("the shared memory cannot be read: {}", crate::io_words::why(&std::io::Error::last_os_error())));
    }
    // SAFETY: `at` points at `length` readable bytes while the mapping stands, and `before + wanted == length`.
    let bytes = unsafe { std::slice::from_raw_parts((at as *const u8).add(before), wanted) }.to_vec();
    // SAFETY: the mapping that was made above, with the length that it was made with.
    unsafe { libc::munmap(at, length) };
    Ok(bytes)
}
