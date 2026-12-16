//! What a command printed, whole, in a file of Cursio's own.
//!
//! The program of an agent tells a window of a long output only what fits one event (`acp::transcript::whole_of`: some hundred lines, in at most
//! `osc::REPORT_LIMIT` bytes), so a card that was opened to all of its lines of a build that printed a hundred thousand showed those few hundred and said how many it
//! had left out. The program now files the lines it was given, all of them, under `tool-output/` in Cursio's own folder, and tells the window which file
//! (`Event::Filed`). The window reads from it the rows that a card can set (`WINDOW`: the first lines, the last, and the count of the lines between them) and keeps them
//! as the call's `whole`; what is read is never more than a card draws, however long the file is.
//!
//! What a window is asked to read is a NAME that `file_away` made (sixteen hex digits and `.out`), looked for in the folder of its own computer and nowhere else: a
//! window that shows a Thread of another computer finds no such file and keeps what the event told, and an event can never name a path. The files are no part of a
//! Thread: they are a cache of what the agents printed, a file is the same name for the same text, and the oldest go (`sweep`).

use super::Detail;
use std::collections::BTreeSet;
use std::io::{ErrorKind, Read as _, Seek as _, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, SystemTime};

/// How many rows a card sets of what a command printed, at most: its first lines, its last, and the one row that says how many lie between them.
pub const WINDOW: usize = 2000;
/// How many of those rows are the first lines of the output.
const FIRST: usize = 500;
/// How many are the last lines of it (the rest of the window is the row that says how many were left out).
const LAST: usize = WINDOW - FIRST - 1;
/// How many bytes are read from the head of a file that is longer than what is read of both ends, and how many from its tail: a line is cut at 160 characters where it is
/// told (`acp::transcript::held_line`), so this holds the lines that are wanted of each end.
const READ_FIRST: u64 = 384 * 1024;
const READ_LAST: u64 = 1024 * 1024;
/// How long a file stays after it was last made or asked for.
const KEPT_FOR: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// How many bytes the folder holds before the oldest files go, whatever their age.
const MOST_BYTES: u64 = 512 * 1024 * 1024;

/// Where the files are: `tool-output/` in Cursio's own folder.
pub(super) fn folder() -> PathBuf {
    crate::config::data_dir().join("tool-output")
}

/// Whether `name` is a name that `file_away` makes: sixteen lower-case hex digits and `.out`. Nothing else is opened, whatever an event says.
pub(super) fn is_name(name: &str) -> bool {
    name.strip_suffix(".out").is_some_and(|stem| stem.len() == 16 && stem.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)))
}

/// The name of the file that holds `text`: the same text is the same name, so a Thread that is told again from its session, or a command that printed what another did,
/// is one file.
fn name_of(text: &str) -> String {
    use std::hash::{DefaultHasher, Hash as _, Hasher as _};
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    format!("{:016x}.out", hasher.finish())
}

/// Makes the file as young as this telling is, so that the sweep does not take a file that a Thread still reads from. False where the file is not there any more (the sweep of another
/// window took it after it was looked at): it is to be written again. A file that cannot be opened for writing is there still, and is read as it is.
pub(super) fn touched(path: &Path) -> bool {
    match std::fs::OpenOptions::new().write(true).open(path) {
        Ok(file) => {
            let _ = file.set_modified(SystemTime::now());
            true
        }
        Err(error) => error.kind() != ErrorKind::NotFound,
    }
}

/// Files the lines that a call printed, all of them, one to a line of the file. The name of the file and how many lines it holds, or none where the lines could not
/// be kept (a window then has the part that was told, as it had before).
pub fn file_away(printed: &[Detail]) -> Option<(String, usize)> {
    file_into(&folder(), printed)
}

/// `file_away` into the folder that is given: what is there already is asked for again and not written again (a Thread that is told again from its session files the same texts
/// at each open), and the folder is looked through once for what is too old and for what a crash left (`sweep_once`), at the first file that is made in it, and not at each.
pub(super) fn file_into(folder: &Path, printed: &[Detail]) -> Option<(String, usize)> {
    let mut text = String::new();
    let mut count = 0usize;
    for line in printed {
        let Detail::Output(words) = line else { continue };
        // A line is one line of the file: one that holds a break was told as one line and is read as one.
        if words.contains(['\n', '\r']) {
            text.push_str(&words.replace(['\n', '\r'], " "));
        } else {
            text.push_str(words);
        }
        text.push('\n');
        count += 1;
    }
    if count == 0 {
        return None;
    }
    let name = name_of(&text);
    let path = folder.join(&name);
    // A file of the length of the text is the text (the name is made of it): it is asked for again, and is as young as this telling is. One that is new, or is cut or is another text that came to
    // the same name, or is gone since it was looked at, is written, whole.
    let whole = std::fs::metadata(&path).is_ok_and(|seen| seen.len() == text.len() as u64);
    if !whole || !touched(&path) {
        crate::atomic_file::write_quick_in_swept_folder(&path, text.as_bytes(), crate::atomic_file::PRIVATE).ok()?;
        sweep_once(folder);
    }
    Some((name, count))
}

/// The rows that a card can be opened to, from the file `name` that holds `told` lines: all of them where they fit `WINDOW`, else the first `FIRST` lines, a `Detail::Left` that
/// counts the lines between, and the last `LAST`. None for a name that `file_away` did not make, a file that is not here (it is on another computer, or it went with the
/// sweep), and one that cannot be read or does not hold what the event said.
pub fn whole_of_file(name: &str, told: usize) -> Option<Vec<Detail>> {
    whole_in(&folder(), name, told)
}

/// `whole_of_file` for the folder that is given.
pub(super) fn whole_in(folder: &Path, name: &str, told: usize) -> Option<Vec<Detail>> {
    if !is_name(name) {
        return None;
    }
    let mut file = std::fs::File::open(folder.join(name)).ok()?;
    let length = file.metadata().ok()?.len();
    let rows = |lines: &[&str]| -> Vec<Detail> { lines.iter().map(|line| Detail::Output((*line).to_string())).collect() };
    if length <= READ_FIRST + READ_LAST {
        let mut bytes = Vec::with_capacity(length as usize);
        file.read_to_end(&mut bytes).ok()?;
        let text = String::from_utf8_lossy(&bytes);
        let lines: Vec<&str> = text.lines().collect();
        if lines.len() <= WINDOW {
            return Some(rows(&lines));
        }
        let mut whole = rows(&lines[..FIRST]);
        whole.push(Detail::Left(lines.len() - FIRST - LAST));
        whole.extend(rows(&lines[lines.len() - LAST..]));
        return Some(whole);
    }
    // A file that is longer is read at its two ends, each as far as it is wanted, and what lies between is counted by what the event told.
    let mut head = Vec::new();
    file.by_ref().take(READ_FIRST).read_to_end(&mut head).ok()?;
    // The last line of that part may be a part of a line: it goes, and a part that holds no line at all gives none.
    let head = head.iter().rposition(|byte| *byte == b'\n').map_or(&head[..0], |end| &head[..=end]);
    let head = String::from_utf8_lossy(head);
    let first: Vec<&str> = head.lines().take(FIRST).collect();
    file.seek(SeekFrom::Start(length - READ_LAST)).ok()?;
    let mut tail = Vec::new();
    file.read_to_end(&mut tail).ok()?;
    // Its first line is the end of one that began before it: it goes.
    let tail = tail.iter().position(|byte| *byte == b'\n').map_or(&tail[..0], |start| &tail[start + 1..]);
    let tail = String::from_utf8_lossy(tail);
    let last_lines: Vec<&str> = tail.lines().collect();
    let last = &last_lines[last_lines.len().saturating_sub(LAST)..];
    if told < first.len() + last.len() {
        return None;
    }
    let mut whole = rows(&first);
    let between = told - first.len() - last.len();
    if between > 0 {
        whole.push(Detail::Left(between));
    }
    whole.extend(rows(last));
    Some(whole)
}

/// Takes the files that are too old, and then the oldest while the folder holds too much, out of the folder, and the pieces that a crash left (`sweep_to`). Looked for once in each process
/// for a folder, at the first file that is made in it: the files that a Thread is told again with are there already and make no look, and a folder is never looked through for each of them.
fn sweep_once(folder: &Path) {
    static SWEPT: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());
    if SWEPT.lock().unwrap_or_else(PoisonError::into_inner).insert(folder.to_path_buf()) {
        sweep(folder, SystemTime::now());
    }
}

/// The sweep of `sweep_once`, for a folder and a time that a test chooses.
pub(super) fn sweep(folder: &Path, now: SystemTime) {
    sweep_to(folder, now, MOST_BYTES);
}

/// The sweep with the size that the folder may hold: the files are kept from the newest on until they come to `most` bytes, and the rest go with those that are too old. The one look at the
/// folder also takes away the pieces that writers that are gone left of any file of it (`atomic_file::is_dead_piece`), which no write looks for any more.
pub(super) fn sweep_to(folder: &Path, now: SystemTime, most: u64) {
    #[cfg(test)]
    crate::atomic_file::kit::note_look();
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    let mut files: Vec<(SystemTime, u64, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else { continue };
        if is_name(&name) {
            if let Ok(seen) = entry.metadata()
                && let Ok(modified) = seen.modified()
            {
                files.push((modified, seen.len(), entry.path()));
            }
        } else if crate::atomic_file::is_dead_piece(&name, is_name) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    files.sort_by_key(|file| std::cmp::Reverse(file.0));
    let mut held = 0u64;
    for (time, size, path) in files {
        held = held.saturating_add(size);
        if held > most || now.duration_since(time).is_ok_and(|age| age > KEPT_FOR) {
            let _ = std::fs::remove_file(path);
        }
    }
}
