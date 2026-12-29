//! The writing of a keep (`remarks.rs` says what a keep is): the number that is chosen, the files that are written one by one, and the old keeps that
//! go. Everything here takes the folder it works in, so that a test gives it one of its own in `/tmp`; the window gives it `remarks::root()`.

use super::{DESCRIBE_FILE, LOG_FILE, NO_WORDS, PANES_FILE, PICTURE_FILE, REMARK_FILE, SCENE_FILE};
use crate::atomic_file::{self, PRIVATE};
use crate::os_fs::DirBuilderExt as _;
use crate::zone::Zone;
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};

/// How many keeps stay: the newest. A keep that is past them goes whole, with its folder.
pub const KEEP_NEWEST: usize = 200;

/// How many lines of the window's log a keep has (`LOG_FILE`).
pub const LOG_LINES: usize = 50;

/// The most letters of the words that are kept. A sheet takes a line, not a letter, so this is for a line that was pasted.
const WORDS_LETTERS: usize = 1000;

/// How many numbers are tried before a keep says that all of them are taken: two windows that keep at the same moment take two, and nothing takes a thousand.
const MOST_TRIES: u32 = 1000;

/// How much of the end of the window's log is read: the log is at most this long by its own rule (`window_log::MOST`), and a file that was made longer by
/// someone else is not read whole.
const LOG_READ_MOST: u64 = 256 * 1024;

// ---- when ---------------------------------------------------------------------------------------------------------------------------

/// When a keep was made, and the zone that the clock of the keep is told in.
pub struct Moment {
    unix: i64,
    zone: Zone,
}

impl Moment {
    /// Now, in the zone of this computer.
    pub fn now() -> Moment {
        let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64);
        Moment { unix, zone: Zone::local() }
    }

    /// An instant (seconds since 1970-01-01 00:00 UTC) in a zone that is given: for a test, which must not depend on the zone of the computer it runs on. The tests of a keep are for a Unix (they set
    /// the mode of a folder), so a build for Windows has no use for it.
    #[cfg(all(any(test, test_support), unix))]
    pub fn at(unix: i64, zone: Zone) -> Moment {
        Moment { unix, zone }
    }

    /// The clock with its distance from UTC: `2026-12-01 22:41:07 +03:00`.
    pub fn clock(&self) -> String {
        let civil = self.zone.civil(self.unix);
        let offset = self.zone.offset_at(self.unix);
        let sign = if offset < 0 { '-' } else { '+' };
        let (hours, minutes) = (offset.abs() / 3600, offset.abs() % 3600 / 60);
        format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02} {sign}{hours:02}:{minutes:02}", civil.year, civil.month, civil.day, civil.hour, civil.minute, civil.second)
    }

    /// What the zone is called, as the computer says it.
    pub fn zone_name(&self) -> &str {
        self.zone.name()
    }
}

// ---- what is kept ---------------------------------------------------------------------------------------------------------------

/// What a window gathered at the press of the key, one thing for each file. An `Err` is the reason a piece could not be gathered, in words that go after
/// `not kept, because`; a piece that failed is told in `remark.txt` and the others are kept.
pub struct Gathered {
    pub describe: Result<String, String>,
    pub log_tail: Result<String, String>,
    pub scene: Result<String, String>,
    pub panes: Result<String, String>,
    pub picture: Result<Vec<u8>, String>,
}

impl Gathered {
    /// The pieces in the order they are written, each with the name of its file.
    fn pieces(self) -> [(&'static str, Result<Vec<u8>, String>); 5] {
        [
            (DESCRIBE_FILE, self.describe.map(String::into_bytes)),
            (LOG_FILE, self.log_tail.map(String::into_bytes)),
            (SCENE_FILE, self.scene.map(String::into_bytes)),
            (PANES_FILE, self.panes.map(String::into_bytes)),
            (PICTURE_FILE, self.picture),
        ]
    }
}

/// The pieces that depend on what the system or the machine has to give: a window that has written no log yet has none to read, and a build that is shipped draws no picture of its
/// window (`remark_picture.rs`). A keep without one of them is whole all the same: `remark.txt` says why it is missing, and the line at the window's foot does not say it is lost.
const BEST_EFFORT: [&str; 2] = [LOG_FILE, PICTURE_FILE];

/// What a keep came to.
#[derive(Debug)]
pub struct Kept {
    /// The number of the keep: the folder is `name_of` it in the root that was asked.
    pub number: u64,
    /// The pieces that are not in the folder, each with why.
    pub missing: Vec<(&'static str, String)>,
}

impl Kept {
    /// The pieces that are not in the folder and that a keep is not whole without: what the window said of itself, the scene and the panes. The pieces of `BEST_EFFORT` are left out.
    pub fn lost(&self) -> Vec<&'static str> {
        self.missing.iter().map(|(name, _)| *name).filter(|name| !BEST_EFFORT.contains(name)).collect()
    }
}

/// The words as one line: a line break, a tab or any other control character is a space, runs of blanks are one, the ends are trimmed, and a line past
/// `WORDS_LETTERS` is cut at a whole letter. What comes out has no line break, so no word of a person can pass for a fact of its own in `remark.txt`.
pub fn clean_line(typed: &str) -> String {
    let spaced: String = typed.chars().map(|ch| if ch.is_control() { ' ' } else { ch }).collect();
    let one = spaced.split_whitespace().collect::<Vec<_>>().join(" ");
    crate::graphemes::head(&one, WORDS_LETTERS).trim_end().to_string()
}

/// The text of `remark.txt`: one fact on a line, `name: value`, the same names in the same order for every keep, then one line for each piece that is not
/// kept (`window.png: not kept, because ...`). The words come first, and have no line break, so they cannot say a fact of their own.
pub fn remark_text(words: &str, at: &Moment, build: &str, version: &str, kept: &[&str], missing: &[(&str, String)]) -> String {
    let words = clean_line(words);
    let words = if words.is_empty() { NO_WORDS } else { &words };
    let files = if kept.is_empty() { "none".to_string() } else { kept.join(", ") };
    let mut text = format!(
        "remark: {words}\nwhen: {}\nzone: {}\nbuild: {}\nversion: {}\nkept: {files}\n",
        at.clock(),
        clean_line(at.zone_name()),
        clean_line(build),
        clean_line(version),
    );
    for (name, why) in missing {
        text.push_str(&format!("{name}: not kept, because {}\n", clean_line(why)));
    }
    text
}

/// Keeps what a window gathered, with the words that were written, as the next number in `root`. Every piece is written by itself, whole or not at all
/// (`atomic_file::write`, mode 0600) in a folder of mode 0700, and `remark.txt` last. A piece that fails stops none of the others and is told in `remark.txt`.
/// What stops the keep is a folder that cannot be made, or a `remark.txt` that cannot be written: the half that was made is taken away, and the reason is
/// returned in words that go after a colon. The old keeps past `KEEP_NEWEST` go afterwards, and a failure to remove them does not fail this one.
pub fn keep(root: &Path, words: &str, gathered: Gathered, at: &Moment, build: &str, version: &str) -> Result<Kept, String> {
    keep_with(root, words, gathered, at, build, version, &|file, bytes| atomic_file::write(file, bytes, PRIVATE))
}

/// `keep` with the writing of one file given, so that a test can make a disk that is full for one piece or for all of them.
pub fn keep_with(
    root: &Path,
    words: &str,
    gathered: Gathered,
    at: &Moment,
    build: &str,
    version: &str,
    write: &dyn Fn(&Path, &[u8]) -> std::io::Result<()>,
) -> Result<Kept, String> {
    let (number, folder) = claim(root).map_err(|error| crate::io_words::why_at(root, &error))?;
    let mut kept: Vec<&'static str> = Vec::new();
    let mut missing: Vec<(&'static str, String)> = Vec::new();
    for (name, piece) in gathered.pieces() {
        let file = folder.join(name);
        match piece.and_then(|bytes| write(&file, &bytes).map_err(|error| crate::io_words::why_at(&file, &error))) {
            Ok(()) => kept.push(name),
            Err(why) => missing.push((name, why)),
        }
    }
    let text = remark_text(words, at, build, version, &kept, &missing);
    if let Err(error) = write(&folder.join(REMARK_FILE), text.as_bytes()) {
        let why = crate::io_words::why_at(&folder, &error);
        let _ = std::fs::remove_dir_all(&folder);
        return Err(why);
    }
    prune(root, KEEP_NEWEST);
    Ok(Kept { number, missing })
}

/// The folder of the next keep, made: `root` is made for the person alone where it is not there (one that is there and is not is refused: what is kept in it is the
/// person's), the number is the one after the newest that is there, and the folder is taken by `mkdir`, which says that a name is taken, so that two windows that keep at
/// the same moment get two numbers and neither writes into the other's.
fn claim(root: &Path) -> std::io::Result<(u64, PathBuf)> {
    atomic_file::private_folder(root)?;
    let mut next = super::numbers(root)?.last().map_or(1, |(number, _)| number + 1);
    for _ in 0..MOST_TRIES {
        let folder = root.join(super::name_of(next));
        match std::fs::DirBuilder::new().mode(0o700).create(&folder) {
            Ok(()) => return Ok((next, folder)),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => next += 1,
            Err(error) => return Err(error),
        }
    }
    Err(Error::other("all the numbers that were tried are taken"))
}

/// Removes the oldest keeps, whole, so that `keep_newest` stay; says how many went. A keep that cannot be removed stays, and is tried again by the next keep.
pub fn prune(root: &Path, keep_newest: usize) -> usize {
    let Ok(all) = super::numbers(root) else { return 0 };
    let excess = all.len().saturating_sub(keep_newest);
    all.iter().take(excess).filter(|(_, folder)| std::fs::remove_dir_all(folder).is_ok()).count()
}

/// The last `lines` lines of a log, as it has them: the whole file where it is not longer than `LOG_READ_MOST`, and from the first whole line of its end where it is.
/// The reason, where the file cannot be read, goes after `not kept, because`.
pub fn log_tail(path: &Path, lines: usize) -> Result<String, String> {
    use std::io::{Read as _, Seek as _, SeekFrom};
    let unreadable = |error: Error| format!("{} cannot be read: {}", path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned()), crate::io_words::why_at(path, &error));
    let mut file = std::fs::File::open(path).map_err(unreadable)?;
    let size = file.metadata().map_err(unreadable)?.len();
    let cut = size > LOG_READ_MOST;
    if cut {
        file.seek(SeekFrom::Start(size - LOG_READ_MOST)).map_err(unreadable)?;
    }
    let mut bytes = Vec::new();
    file.take(LOG_READ_MOST).read_to_end(&mut bytes).map_err(unreadable)?;
    let text = String::from_utf8_lossy(&bytes);
    let mut all: Vec<&str> = text.lines().collect();
    // Where the file was read from the middle, its first line is the end of one.
    if cut && !all.is_empty() {
        all.remove(0);
    }
    let from = all.len().saturating_sub(lines);
    let mut tail = all[from..].join("\n");
    if !tail.is_empty() {
        tail.push('\n');
    }
    Ok(tail)
}
