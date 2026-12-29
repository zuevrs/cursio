//! Cursio's own record of the commands that were run in its panes: when, in which folder, and how each one ended.
//!
//! The shell's file says what was run and, at best, when. It does not say where, and it does not say whether it worked,
//! which are the two things that make a command likely to be wanted again (`rank`). A pane of Cursio knows both: the line
//! was seen at Enter, the folder is the pane's, and the shell that says where its commands end (`marks`) says the status.
//! They are kept in a small file of Cursio's own, in its data folder, beside the shell's file and never in place of it, and
//! nothing of the user's is read or written for it.
//!
//! The file is as small as it can be and holds no secret:
//! - it keeps the last `MAX_RUNS` runs of the last `KEEP_DAYS` days and is rewritten smaller when it passes that, so a file
//!   that is never looked at does not grow without end, and only the last `READ` bytes of it are ever read;
//! - a line is written only if it was typed to be remembered: a command that begins with a space is the way a shell's user
//!   says "do not keep this" (`HISTCONTROL=ignorespace`, zsh's `HIST_IGNORE_SPACE`), and it is kept here no more than
//!   there; nor is a line that looks like a secret (`secret`), is longer than a command is, holds a control character, or
//!   only leaves the shell (`exit`, `clear`);
//! - a run is written for the folder it is known to have been in (a run in no known folder says nothing a ranking could
//!   use, so it is not written) and the outcome it is known to have had: a run whose end was not heard is written with no
//!   status, never with a zero.
//!
//! What is read back is checked again by the same rules, so a file that was edited by hand or by a newer Cursio cannot
//! bring in a line that would not have been written.

use serde::{Deserialize, Serialize};
use std::io::{Read as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The name of the file in Cursio's data folder.
pub const FILE: &str = "terminal-runs.jsonl";

/// The most runs that are kept, in memory and in the file. A prompt is typed at a few hundred commands a day at most.
pub const MAX_RUNS: usize = 4000;

/// A run older than this many days is forgotten: what was run in a folder half a year ago is no longer what is wanted there,
/// and the ranking looks at far fewer days than this.
pub const KEEP_DAYS: u64 = 180;

/// How much of the end of the file is read. Four thousand runs are about half of this.
const READ: u64 = 1 << 20;

/// A line longer than this many characters is a paste of something else, not a command to be found again by a few letters.
const LONGEST: usize = 400;

/// A folder longer than this is not a folder to be remembered.
const FOLDER_LONGEST: usize = 400;

const DAY_MS: u64 = 86_400_000;

/// One command that was run, and where and how.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    /// When it was sent, in milliseconds since the epoch.
    pub at: u64,
    /// The folder the shell was in.
    pub folder: String,
    /// The command as it was typed, without the blanks round it.
    pub line: String,
    /// The status it ended with, when the shell said one.
    pub exit: Option<i32>,
}

/// What a row of the file looks like. The names are whole words so that whoever opens the file knows what it is.
#[derive(Serialize, Deserialize)]
struct Row {
    at: u64,
    folder: String,
    line: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    exit: Option<i32>,
}

/// The runs, in memory and, when it has a place, in a file.
pub struct Log {
    file: Option<PathBuf>,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// The oldest first. Shared with whoever is choosing a suggestion from it, so that a note does not wait for them.
    runs: Arc<Vec<Run>>,
    /// How many rows were added to the file since it was last rewritten.
    appended: usize,
}

impl Log {
    /// A record that lives as long as the window does and is written nowhere: for a computer that is not this one (its
    /// folders are not this Mac's), and for whatever must not touch the disk.
    pub fn in_memory() -> Log {
        Log { file: None, state: Mutex::new(State::default()) }
    }

    /// The record kept in this file, read as it is now. A file that is not there is an empty record. So is a file that is there but cannot be read just
    /// now (another program keeps others from reading it, or holds a lock on it): it is left as it is, what is noted goes on at its end, and a later
    /// start that can read it makes it smaller.
    pub fn open(file: PathBuf, now: u64) -> Log {
        let read = read_runs(&file, now);
        let readable = read.is_ok();
        let runs = read.unwrap_or_default();
        // The length of a file can be had when its bytes cannot be read. Only a record that was read is made smaller: made from a failed read, it would be
        // empty and written over the whole file.
        let too_many = readable && (std::fs::metadata(&file).is_ok_and(|meta| meta.len() > READ / 2) || runs.len() >= MAX_RUNS);
        let log = Log { file: Some(file), state: Mutex::new(State { runs: Arc::new(runs), appended: 0 }) };
        if too_many {
            log.rewrite();
        }
        log
    }

    /// The runs, the oldest first, as they are now.
    pub fn runs(&self) -> Arc<Vec<Run>> {
        self.lock().runs.clone()
    }

    /// Notes a command that was run. Whether it was kept: a line that is not worth remembering, or run in no known folder,
    /// is not.
    pub fn note(&self, at: u64, folder: &str, raw: &str, exit: Option<i32>) -> bool {
        let Some(line) = worth_keeping(raw) else {
            return false;
        };
        if !fit_folder(folder) {
            return false;
        }
        let run = Run { at, folder: folder.to_string(), line, exit };
        let mut state = self.lock();
        self.append(&run);
        let runs = Arc::make_mut(&mut state.runs);
        runs.push(run);
        if runs.len() > MAX_RUNS {
            let over = runs.len() - MAX_RUNS;
            runs.drain(..over);
        }
        state.appended += 1;
        let rewrite = state.appended > MAX_RUNS;
        drop(state);
        if rewrite {
            self.rewrite();
        }
        true
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// One row at the end of the file, in one write so that two windows do not cut each other's rows in half.
    fn append(&self, run: &Run) {
        let Some(file) = &self.file else { return };
        let mut row = serde_json::to_string(&row_of(run)).unwrap_or_default();
        if row.is_empty() {
            return;
        }
        row.push('\n');
        if let Some(folder) = file.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        if let Some(mut out) = private_append(file) {
            let _ = out.write_all(row.as_bytes());
        }
    }

    /// The file made as small as the record in memory, by writing the new one beside it and moving it over.
    fn rewrite(&self) {
        let Some(file) = &self.file else { return };
        let runs = self.runs();
        let mut text = String::new();
        for run in runs.iter() {
            if let Ok(row) = serde_json::to_string(&row_of(run)) {
                text.push_str(&row);
                text.push('\n');
            }
        }
        // As private as the rows that are added to it (`private_append`), and where a link at the path points (`atomic_file`); a file
        // that cannot be written is left as it was.
        let _ = crate::atomic_file::write_quick(file, text.as_bytes(), crate::atomic_file::PRIVATE);
        self.lock().appended = 0;
    }
}

fn row_of(run: &Run) -> Row {
    Row { at: run.at, folder: run.folder.clone(), line: run.line.clone(), exit: run.exit }
}

/// The file opened to be added to, that only its owner may read: what was run is nobody else's business.
fn private_append(file: &Path) -> Option<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    options.open(file).ok()
}

/// The command a typed line is, if it is one to be remembered: with the blanks round it taken off, and none of what is
/// left out (see the top of this file). The same question is asked of what is read back.
pub fn worth_keeping(raw: &str) -> Option<String> {
    if raw.starts_with(char::is_whitespace) {
        return None;
    }
    let line = raw.trim();
    if line.is_empty() || line.chars().count() > LONGEST || line.chars().any(char::is_control) {
        return None;
    }
    if !crate::history::worth_looking_for(line) || super::secret::looks_secret(line) {
        return None;
    }
    Some(line.to_string())
}

/// Whether this is a folder to be remembered: a whole path that is not too long and has no control character in it. Asked when a run
/// is noted and again when one is read back, as the top of this file says of every rule.
fn fit_folder(folder: &str) -> bool {
    crate::os_paths::is_rooted(folder) && folder.len() <= FOLDER_LONGEST && !folder.chars().any(char::is_control)
}

/// The runs in the last bytes of the file that are still to be believed, the oldest first, at most `MAX_RUNS`. A file that is not there has none. A file that is
/// there and cannot be read is an `Err`, not a file with nothing in it: a record made from it must not be written over it (`Log::open`).
fn read_runs(file: &Path, now: u64) -> std::io::Result<Vec<Run>> {
    let mut open = match std::fs::File::open(file) {
        Ok(open) => open,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let length = open.metadata()?.len();
    let bytes = tail_of(&mut open, length)?;
    Ok(runs_in(&bytes, now))
}

/// The last `READ` bytes of the file (`length` bytes in all), or all of it when that is less, without a first row that the cut may have made part of. A read
/// that fails on the way is an `Err`, and the bytes it did get are dropped: they are a part of the file, not the record.
fn tail_of(open: &mut (impl std::io::Read + std::io::Seek), length: u64) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    if length > READ {
        open.seek(SeekFrom::Start(length - READ))?;
        open.by_ref().take(READ).read_to_end(&mut bytes)?;
        // The first row is probably cut: it is not trusted.
        if let Some(at) = bytes.iter().position(|&byte| byte == b'\n') {
            bytes.drain(..=at);
        }
    } else {
        open.read_to_end(&mut bytes)?;
    }
    Ok(bytes)
}

/// The runs that the bytes of a record say, the oldest first, at most `MAX_RUNS`: a row that is cut, or is not to be believed, is passed over.
fn runs_in(bytes: &[u8], now: u64) -> Vec<Run> {
    let since = now.saturating_sub(KEEP_DAYS * DAY_MS);
    let text = String::from_utf8_lossy(bytes);
    let mut runs: Vec<Run> = text
        .lines()
        .filter_map(|line| serde_json::from_str::<Row>(line).ok())
        .filter(|row| row.at >= since && fit_folder(&row.folder))
        .filter_map(|row| Some(Run { at: row.at, folder: row.folder, line: worth_keeping(&row.line)?, exit: row.exit }))
        .collect();
    if runs.len() > MAX_RUNS {
        let over = runs.len() - MAX_RUNS;
        runs.drain(..over);
    }
    runs
}

/// A command that was sent with Enter and whose end has not been heard yet.
///
/// The line is exact when it is read at Enter (what is between where the line began and the cursor), which is more than a
/// shell's marks can say of it: a prompt on the right is on the same row as the command. How it ended is said by the
/// shell some time later, and is read when the next line is begun.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sent {
    pub at: u64,
    pub folder: String,
    pub line: String,
    /// How many commands had ended in the pane when this one was sent.
    pub ended_before: usize,
}

impl Sent {
    /// The status that this command ended with, given the status of every command that has ended in the pane since it began
    /// to be asked, the oldest first: that of the last one, if there is one more than there was. A pane whose shell says
    /// nothing of where its commands end has no more, and the outcome stays unknown; so does one in which the marks that
    /// were counted have since scrolled away (it is then not known which is which, and a guess would be a lie).
    pub fn outcome(&self, ended: &[Option<i32>]) -> Option<i32> {
        if ended.len() > self.ended_before { ended.last().copied().flatten() } else { None }
    }
}

#[cfg(test)]
mod link_tests;

#[cfg(test)]
mod windows_paths_tests;

#[cfg(test)]
mod unread_tests;

#[cfg(test)]
mod interrupted_read_tests;
