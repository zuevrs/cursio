//! The bytes of a Kitty picture that a program names by a file (`t=f`, and `t=t` for one that the terminal removes once it has read it)
//! instead of sending them (`fix150`, b461). The name comes from the program in the pane, so only what the protocol lets a terminal take
//! is read: a regular file, not under `/proc`, `/sys` or `/dev` (but `/dev/shm`, where a program on Linux puts such a file), and no
//! more than the store keeps. The window reads it, so it is only asked of a pane whose program runs on this computer (`ImageStore`).

use super::MAX_BYTES;
use std::io::{Read as _, Seek as _, SeekFrom};
use std::os::unix::fs::OpenOptionsExt as _;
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
    let path = std::fs::canonicalize(path).map_err(|error| unreadable(&error))?;
    if in_the_system(&path) {
        return Err("a file of the system folders (/proc, /sys, /dev) is not read".into());
    }
    // A pipe that nobody writes to would hold an open for ever, and a device is read for ever: the file is opened without waiting and
    // looked at once it is open, so that it is the thing that was looked at and not what the name has led to since.
    let mut file = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(&path).map_err(|error| unreadable(&error))?;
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
        .filter_map(|folder| std::fs::canonicalize(folder).ok())
        .any(|folder| path.starts_with(folder));
    named && temporary && std::fs::remove_file(path).is_ok()
}
