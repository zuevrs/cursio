//! What the schedules did: each run, kept in a history file next to the session server's other state, and what of it
//! is news for the person (the inbox that the rail and the card will show).
//!
//! The file is JSON lines and only ever appended to: a run's line is written when it starts and again each time it
//! changes (a seat waits on a question, it finishes, the person has read it). The last line of a run is the run. When
//! the file has grown, it is written again with one line per run, the newest 500, through a temporary file and a
//! rename, so a crash leaves the old file or the new one and never half of either.

use serde::{Deserialize, Serialize};
use std::io::Write as _;
use crate::os_fs::{FileExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

mod blame;
pub use blame::Blame;
pub mod summary;

/// How many runs are kept.
pub const MOST_RUNS: usize = 500;
/// The file is written again when it is bigger than this, so that it holds the runs and not all their changes.
const TIDY_BYTES: u64 = 256 * 1024;
/// A file this big is not read: it is not ours, or something has gone wrong.
const MOST_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Running,
    /// A seat waits on a question that only the person can answer.
    NeedsYou,
    Done,
    Failed,
    /// Still going at `max_minutes`.
    TimedOut,
    /// Not started: the run before it was still going, or it was missed by too long.
    Skipped,
    /// Its free check (`only_if`) printed nothing, so there was nothing to do and nothing was started: no agent was woken, and no request was spent.
    Quiet,
}

impl Status {
    pub fn word(self) -> &'static str {
        match self {
            Status::Running => "running",
            Status::NeedsYou => "needs you",
            Status::Done => "done",
            Status::Failed => "failed",
            Status::TimedOut => "timed out",
            Status::Skipped => "skipped",
            Status::Quiet => "quiet",
        }
    }

    /// Nothing more happens to it.
    pub fn over(self) -> bool {
        !matches!(self, Status::Running | Status::NeedsYou)
    }
}

/// How a run stands or ended, as the ONE word that every place says it by: the rail's card, the Automations page, the bar's list, the history and the command line. Five endings (said,
/// quiet, failed, missed, skipped) and the two states of a run that is not over. It is told from a run's status and what started it, and the file of runs is as it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// Still going.
    Running,
    /// A seat waits on a question that only the person can answer.
    NeedsYou,
    /// It ran to its end and has something to read: what its agent said, or what its command printed.
    Said,
    /// Its free check printed nothing, so nothing was started.
    Quiet,
    /// It failed, or it was still going at its time limit.
    Failed,
    /// Its time passed while nothing ran it, and it was too long ago to be made up.
    Missed,
    /// It was not started: the run before it was still going.
    Skipped,
}

impl Ending {
    /// The word in English and lower case, as the command line and the scripts say it. The windows say the same word with a capital and in their language
    /// (`schedule_words::ending_word`).
    pub fn word(self) -> &'static str {
        match self {
            Ending::Running => "running",
            Ending::NeedsYou => "needs you",
            Ending::Said => "said",
            Ending::Quiet => "quiet",
            Ending::Failed => "failed",
            Ending::Missed => "missed",
            Ending::Skipped => "skipped",
        }
    }
}

impl Status {
    /// The ending that the status comes to. `missed` is for a skipped run whose time passed while nothing ran it (what started it is `catch-up`): it is told apart from one that
    /// was not started because the run before it was still going.
    pub fn ending(self, missed: bool) -> Ending {
        match self {
            Status::Running => Ending::Running,
            Status::NeedsYou => Ending::NeedsYou,
            Status::Done => Ending::Said,
            Status::Quiet => Ending::Quiet,
            Status::Failed | Status::TimedOut => Ending::Failed,
            Status::Skipped if missed => Ending::Missed,
            Status::Skipped => Ending::Skipped,
        }
    }
}

/// A pane that a run started.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Seat {
    pub pane: u32,
    pub name: String,
    /// The computer it is on, when it is not this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
    /// Whether the run waits for it: a seat that is only a shell is not an agent that finishes.
    #[serde(default = "yes")]
    pub watch: bool,
}

fn yes() -> bool {
    true
}

/// What the agent of a run used, as the file that it keeps of its session said when the run ended (`Host::spent`). Each part is told only where the agent recorded it: it is not worked out from a time, a price list or a model,
/// and a part that was not recorded is none and never zero. A zero that the agent recorded is a zero.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Spent {
    /// What the agent was given that was new, and what it wrote (`sessions::Usage::total`); what it read again from its cache is not in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens: Option<u64>,
    /// What the agent itself recorded as the cost of the session, in billionths of a dollar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_nanos: Option<u64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub id: u64,
    pub schedule: String,
    /// Seconds since 1970.
    pub started: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished: Option<i64>,
    pub status: Status,
    /// What started it: `schedule`, `catch-up`, `manual`, `file_changed`, `agent_done`, `agent_failed` (a rescuer for an agent that stopped because something went wrong), or what happened on GitHub to which pull request
    /// (`github pr_opened #12`, `scheduler::github::why_of`). A run that was not made because GitHub could not be asked says `github`.
    pub why: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub seats: Vec<Seat>,
    /// What the person should know: the question a seat waits on, the error, the reason it was skipped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// The person has seen how it ended.
    #[serde(default)]
    pub read: bool,
    /// Only the explicit outcome from this run's check. Older records and plain text have no verdict.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finding: Option<bool>,
    /// What its agent used, written when the run ended and kept with the run: none where it was not known (a run from before this was kept, one whose agent kept no file that says it, one that ended
    /// with the server, one that ran out of its time, whose agent went on).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spent: Option<Spent>,
}

/// What the note of a run says when a start of the server found it going and its line had a seat: its pane was started, and went with the server that held it.
pub const STOPPED_WHILE_RAN: &str = "Cursio's background server stopped while it ran";

/// What the note of a run says when a start of the server found it going and its line had no seat. A run is written down before its pane is asked for (`scheduler::Engine::write_ahead`), so a server that
/// stopped just then leaves a line that cannot say whether the pane was ever started: the agent may never have been asked for, or may have been started a moment before the server went. The words say that and no more.
pub const STOPPED_BEFORE_SEAT: &str = "Cursio's background server stopped before it was known whether this run started";

/// Whether a run with this status and note is one that a start of the server ended (`STOPPED_WHILE_RAN`, `STOPPED_BEFORE_SEAT`). Both `Run` and `Item` ask it of the words that they hold, so that a card and the history say it alike.
fn ended_by_a_start_of_the_server(status: Status, note: Option<&str>) -> bool {
    status == Status::Failed && note.is_some_and(|note| note.starts_with(STOPPED_WHILE_RAN) || note.starts_with(STOPPED_BEFORE_SEAT))
}

impl Run {
    /// When the news of it happened: its end, or its start while it goes on.
    pub fn at(&self) -> i64 {
        self.finished.unwrap_or(self.started)
    }

    /// How it stands or ended, in one word (`Ending`).
    pub fn ending(&self) -> Ending {
        self.status.ending(self.why == "catch-up")
    }

    /// Whether this line is the guard's: it says that an Automation was switched off, and it is no run of it.
    pub fn is_guard(&self) -> bool {
        self.status == Status::Skipped && self.why == GUARD
    }

    /// Whether a start of the server ended this run with no seat on its line (`STOPPED_BEFORE_SEAT`): it is not known to have started, and not known to have not. It is counted by itself and is no failure of the
    /// Automation (`summary::Summary::start_unknown`), what it used is told of nobody, and nothing makes it again: its time was used up when its line was written, so only a person's Run now tries it once more.
    pub fn start_unknown(&self) -> bool {
        self.status == Status::Failed && self.seats.is_empty() && self.note.as_deref().is_some_and(|note| note.starts_with(STOPPED_BEFORE_SEAT))
    }

    /// Whether how long this run went is not known, because a start of the server ended it (`STOPPED_WHILE_RAN`, `STOPPED_BEFORE_SEAT`): the end that its line holds is when the server was found stopped, which can be
    /// hours after the run was over or never began, so it is no time that the run took.
    pub fn end_unknown(&self) -> bool {
        ended_by_a_start_of_the_server(self.status, self.note.as_deref())
    }

    /// Whose failure this run was: its own, unless its note says that the provider, a limit or the network failed (`Blame`). Only a run that failed is asked: one that timed out ran past its
    /// time by itself, and the rest did not fail.
    pub fn blame(&self) -> Blame {
        match (self.status, self.note.as_deref()) {
            (Status::Failed, Some(note)) => Blame::of(note),
            _ => Blame::Itself,
        }
    }

    /// Whether this run began the pane `pane` called `name` on `machine` (none: this computer). The name is looked at too: panes that the server starts are numbered from the same
    /// place each time it starts, so an old run's seat can carry the number of a pane that a later start made, and the name of a run's pane (`nightly-7/run`) is never the
    /// name of another.
    pub fn began(&self, pane: u32, name: &str, machine: Option<&str>) -> bool {
        self.seats.iter().any(|seat| seat.pane == pane && seat.machine.as_deref() == machine && seat.name.eq_ignore_ascii_case(name))
    }
}

/// How many runs of one Automation may fail one after another before the guard switches it off: a program that cannot work, or an agent that cannot start, would
/// otherwise go on failing (and an agent on being woken and billed) every time it is due. Only failures that were the run's own count (`Blame`).
pub const GUARD_AFTER: usize = 3;

/// The `why` of the line that the guard writes into the history when it switches an Automation off. The line starts nothing and is read when it is written: it is what
/// the history says of the switch, and the place where the next count of failures begins.
pub const GUARD: &str = "guard";

/// How many runs of `name` ended in a failure of their own one after another, counting back from the newest. A run that failed or timed out adds one; a run that finished well, or whose
/// check was quiet, ends the count, and so does the guard's own line (what failed before the switch-off is not counted again when the person switches the Automation on). A run
/// that goes on, a line of one that was not made (skipped), and a run that the provider, a limit or the network failed (`Blame`) leave the count as it was: what the world did to a run says
/// nothing of whether the Automation works, so a night of outages does not switch off the Automations that it failed.
pub fn failures_in_a_row(history: &[Run], name: &str) -> usize {
    let mut of_it: Vec<&Run> = history.iter().filter(|run| run.schedule == name).collect();
    of_it.sort_by_key(|run| std::cmp::Reverse(run.id));
    let mut count = 0;
    for run in of_it {
        match run.status {
            Status::Failed if !run.blame().counts() => {}
            Status::Failed | Status::TimedOut => count += 1,
            // A quiet run did not fail either: its check ran and had nothing to say.
            Status::Done | Status::Quiet => break,
            Status::Skipped if run.is_guard() => break,
            Status::Skipped | Status::Running | Status::NeedsYou => {}
        }
    }
    count
}

/// The line of the guard that switched `name` off, while that is how the Automation stands: the newest line of its history is the guard's.
pub fn guarded<'a>(history: &'a [Run], name: &str) -> Option<&'a Run> {
    history.iter().filter(|run| run.schedule == name).max_by_key(|run| run.id).filter(|run| run.is_guard())
}

/// The newest run of `name`, which every place that says how an Automation last went asks for: the guard's own line is no run.
pub fn last_run<'a>(history: &'a [Run], name: &str) -> Option<&'a Run> {
    history.iter().filter(|run| run.schedule == name && !run.is_guard()).max_by_key(|run| run.id)
}

/// The run that began the pane `pane` called `name`, from a history oldest first; the newest such run if more than one has the pane. None where no run did.
pub fn began_by<'a>(history: &'a [Run], pane: u32, name: &str, machine: Option<&str>) -> Option<&'a Run> {
    history.iter().rev().find(|run| run.began(pane, name, machine))
}

/// Held while this process writes the file: the scheduler's thread appends to it as runs change, and the server marks
/// runs read for a window, in the same process. A write that is made over (`tidy`) must not swallow a line that is
/// being appended at the same moment.
static WRITING: Mutex<()> = Mutex::new(());

fn writing() -> std::sync::MutexGuard<'static, ()> {
    WRITING.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Where the history is kept.
pub fn path() -> PathBuf {
    crate::config::data_dir().join("schedule-history.jsonl")
}

/// Whether a time of the history is one that a clock and a calendar hold: from 1970 to the last second of the year 9999. The history is read in one place, here, and a
/// line with a time that is not one is a damaged line (a file that was edited by hand or cut and joined): `schedule_cmd`, `schedule_words` and `zone` add to a time, take
/// the difference of two and write them as dates, and a number as large as `i64` holds wraps or panics there.
fn is_a_time(at: i64) -> bool {
    (0..=crate::asked::LAST_SECOND as i64).contains(&at)
}

/// The runs in a history file, oldest first: each run as its last line says, the newest 500. A line that cannot be
/// read is passed over (a line that has a time that no clock holds, `is_a_time`, is one), and a file that is not there is no history.
/// A file that the disk will not give is no history either, here: whoever is to tell the two apart asks `try_load`.
pub fn load(path: &Path) -> Vec<Run> {
    try_load(path).unwrap_or_default()
}

/// `load`, and why where the file is there and gave nothing. A file that is not there, or is there and holds no run, is `Ok` with no runs. What the disk would not give just now
/// (another program has the file, the rights are not the user's, the read failed, the path is a folder) is an `Err` with the disk's own words, and so is a file of more than
/// `MOST_BYTES` (`ErrorKind::FileTooLarge`): none of them is a history with nothing in it, and a place that is about to say that there are no runs, or to make the file over from what
/// it read, must not take the one for the other (`remembered`).
pub fn try_load(path: &Path) -> std::io::Result<Vec<Run>> {
    let meta = match std::fs::metadata(path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    if meta.len() > MOST_BYTES {
        return Err(std::io::Error::new(std::io::ErrorKind::FileTooLarge, format!("it is larger than a history of runs is (over {} MiB)", MOST_BYTES >> 20)));
    }
    match std::fs::read(path) {
        Ok(bytes) => Ok(runs_in(&bytes)),
        // Taken away between the look and the read.
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

/// What a place that goes on with the runs it is given takes from `try_load` (the marks of read, the look of a window, the start of a scheduler): the runs, and none for a file that is over
/// `MOST_BYTES`, which is no history of ours and has no run to give, as it always had none. A failure of the disk stays an `Err`: the file is left as it is, and a later look at it may find the runs.
fn remembered(read: std::io::Result<Vec<Run>>) -> std::io::Result<Vec<Run>> {
    match read {
        Err(error) if error.kind() == std::io::ErrorKind::FileTooLarge => Ok(Vec::new()),
        other => other,
    }
}

/// How many times the history is looked at when a scheduler begins, and how long a look waits for the one before it.
const BEGIN_LOOKS: u32 = 4;
const BEGIN_PAUSE: std::time::Duration = std::time::Duration::from_millis(250);

/// The history for a scheduler that begins, and numbers its runs after the last of it. A file that the disk will not give just now (a scan of it, another program that has it) is looked at again a
/// few times, a moment apart, before it is taken for no history: a scheduler that began with none would number its runs from 1, and the line of each of them would stand in the place of the
/// line of the run of that number from before.
pub fn load_to_begin(path: &Path) -> Vec<Run> {
    load_after_waiting(path, try_load, std::thread::sleep)
}

/// `load_to_begin`, with what reads the file and what waits given, so that a test makes the disk fail as it does, and does not wait.
fn load_after_waiting(path: &Path, mut reading: impl FnMut(&Path) -> std::io::Result<Vec<Run>>, mut wait: impl FnMut(std::time::Duration)) -> Vec<Run> {
    for look in 1..=BEGIN_LOOKS {
        match remembered(reading(path)) {
            Ok(runs) => return runs,
            Err(_) if look < BEGIN_LOOKS => wait(BEGIN_PAUSE),
            Err(_) => {}
        }
    }
    Vec::new()
}

/// The runs that the bytes of a history file say (`load`, with no disk).
fn runs_in(bytes: &[u8]) -> Vec<Run> {
    // Bytes, not a string: a write that was cut inside a letter leaves what is no text, and that line is the one that is passed over, not the whole file.
    let text = String::from_utf8_lossy(bytes);
    let mut runs: Vec<Run> = Vec::new();
    // Where each run stands, by its id: a file that was not tidied holds a line for each thing that changed in each of thousands of runs, and a
    // look through the runs for every line is the square of that (a file of 10 MB took a second).
    let mut places: std::collections::HashMap<u64, usize> = std::collections::HashMap::new();
    // A line ends in `\n`, in `\r\n` (the empty piece between the two is no run) or in a `\r` alone, and none of them is inside a line that was written here (what a note holds of them is written as
    // two letters, a backslash and an `r` or an `n`). A file that a program of Windows saved begins with the mark of its encoding, and two files that were joined hold one in the middle: it is no part
    // of the line that it stands in front of.
    for run in text
        .split(['\r', '\n'])
        .map(|line| line.trim_start_matches('\u{feff}'))
        .filter_map(|line| serde_json::from_str::<Run>(line).ok())
        .filter(|run| is_a_time(run.started) && run.finished.is_none_or(is_a_time))
    {
        match places.get(&run.id) {
            Some(&at) => runs[at] = run,
            None => {
                places.insert(run.id, runs.len());
                runs.push(run);
            }
        }
    }
    runs.sort_by_key(|run| run.id);
    forget_oldest(&mut runs);
    runs
}

/// Lets the oldest runs go when there are more than `MOST_RUNS`, the quiet ones first: a run whose check had nothing to say is the cheapest thing to forget, and an Automation
/// that checks every minute would otherwise push every run that mattered out of the history within hours. `runs` is oldest first.
pub fn forget_oldest(runs: &mut Vec<Run>) {
    let mut over = runs.len().saturating_sub(MOST_RUNS);
    if over == 0 {
        return;
    }
    runs.retain(|run| {
        if over > 0 && run.status == Status::Quiet {
            over -= 1;
            false
        } else {
            true
        }
    });
    if over > 0 {
        runs.drain(..over);
    }
}

/// Writes a line for the run: its start, or what changed. The file is the user's alone (0600).
pub fn record(path: &Path, run: &Run) -> std::io::Result<()> {
    let _held = writing();
    append(path, run)
}

fn append(path: &Path, run: &Run) -> std::io::Result<()> {
    append_reading(path, run, try_load)
}

/// `append`, with what reads the file for the tidy given, so that a test makes it fail as a disk does.
fn append_reading(path: &Path, run: &Run, reading: impl FnOnce(&Path) -> std::io::Result<Vec<Run>>) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut line = serde_json::to_string(run).map_err(std::io::Error::other)?;
    line.push('\n');
    let mut file = std::fs::OpenOptions::new().create(true).read(true).append(true).mode(0o600).open(path)?;
    // A write that was cut leaves half a line with no end, and this line would be read as the rest of it: both would be lost.
    let size = file.metadata()?.len();
    let mut last = [0u8; 1];
    if size > 0 && file.read_at(&mut last, size - 1)? == 1 && last[0] != b'\n' {
        line.insert(0, '\n');
    }
    file.write_all(line.as_bytes())?;
    let size = file.metadata()?.len();
    drop(file);
    if size > TIDY_BYTES {
        // A file that the disk will not give just now (a scan of it holds it, the read failed) is no empty history: made over from nothing it would lose every run in it. It is
        // left as it is, the line that was just written in it, and the next line written tidies it.
        let kept = match reading(path) {
            // A file that is too large to be a history of ours is made over from the run that was just written, and not from nothing: that run would be lost with it.
            Err(error) if error.kind() == std::io::ErrorKind::FileTooLarge => vec![run.clone()],
            other => other?,
        };
        write_whole(path, &kept)?;
    }
    Ok(())
}

/// Writes the file again with a line for each run and no more than the newest 500, so that it never grows past what
/// the runs need.
#[cfg(test)]
pub fn tidy(path: &Path) -> std::io::Result<()> {
    let _held = writing();
    write_whole(path, &load(path))
}

fn write_whole(path: &Path, runs: &[Run]) -> std::io::Result<()> {
    let mut text = String::new();
    for run in runs {
        text.push_str(&serde_json::to_string(run).map_err(std::io::Error::other)?);
        text.push('\n');
    }
    // Whole or not at all, on the disk, for the person alone, and where a link at the path points (`atomic_file`).
    crate::atomic_file::write(path, text.as_bytes(), crate::atomic_file::PRIVATE)
}

/// Marks runs as read. How many were not read before.
pub fn mark_read(path: &Path, ids: &[u64]) -> std::io::Result<usize> {
    let _held = writing();
    let mut changed = 0;
    // A history that cannot be read is told as that, and not as one with nothing to mark.
    for mut run in remembered(try_load(path))? {
        if ids.contains(&run.id) && !run.read {
            run.read = true;
            append(path, &run)?;
            changed += 1;
        }
    }
    Ok(changed)
}

/// A run that is news for the person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub run: u64,
    pub schedule: String,
    pub status: Status,
    /// When it became news.
    pub at: i64,
    /// When it began, and when it ended (not yet, while it goes on or waits on the person).
    pub started: i64,
    pub finished: Option<i64>,
    pub note: Option<String>,
    /// Its panes, to open the run as tabs.
    pub seats: Vec<Seat>,
}

impl Item {
    /// Whether how long the run went is not known, because a start of the server ended it (`Run::end_unknown`): its end is when the server was found stopped, which is when it became news and no time that it took.
    pub fn end_unknown(&self) -> bool {
        ended_by_a_start_of_the_server(self.status, self.note.as_deref())
    }
}

/// Whether a run is news for the person: it is over and not read yet, or it waits on the person (then it is news until
/// answered, read or not). Skipped runs are not news, and neither are quiet ones: a check that had nothing to say has nothing to tell.
pub fn is_news(run: &Run) -> bool {
    match run.status {
        Status::NeedsYou => true,
        Status::Done | Status::Failed | Status::TimedOut => !run.read,
        Status::Running | Status::Skipped | Status::Quiet => false,
    }
}

/// What of the history is news, newest first.
pub fn inbox(history: &[Run]) -> Vec<Item> {
    let mut items: Vec<Item> = history
        .iter()
        .filter(|run| is_news(run))
        .map(|run| Item {
            run: run.id,
            schedule: run.schedule.clone(),
            status: run.status,
            at: run.at(),
            started: run.started,
            finished: run.finished,
            note: run.note.clone(),
            seats: run.seats.clone(),
        })
        .collect();
    items.sort_by(|a, b| b.at.cmp(&a.at).then(b.run.cmp(&a.run)));
    items
}

/// The runs that are news, whole and oldest first as the history has them: what the server tells a window that asks
/// for the news, for it to make its inbox of.
pub fn news(history: &[Run]) -> Vec<Run> {
    history.iter().filter(|run| is_news(run)).cloned().collect()
}

/// What the server tells a window that asks for the runs (`Request::Runs`): the news, or all that is kept.
pub fn asked(path: &Path, news_only: bool) -> Vec<Run> {
    let history = looked_at(path);
    if news_only { news(&history) } else { history }
}

/// A file as it was when it was last read: how long it was and when it was written.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Stamp {
    len: u64,
    written: std::time::SystemTime,
}

/// How long a file has to have stood as it is for what was read of it to be kept: a stamp is only as fine as the clock of the disk, so a file that was written a
/// moment ago may be written again under the same stamp, and is read at every ask until it has stood.
const STOOD: std::time::Duration = std::time::Duration::from_secs(2);

/// The runs that were read from each history file, with the stamp the file had when they were.
type Kept = std::collections::HashMap<PathBuf, (Stamp, Vec<Run>)>;

/// What was read of each history file, with the stamp the file had: a window asks for the news every few seconds for as long as it lives and the file has not
/// changed in nearly all of those asks, so a file that stands as it did is not read and parsed again.
static READ: Mutex<Option<Kept>> = Mutex::new(None);

#[cfg(test)]
thread_local! {
    /// How many times this thread had a history file read by `looked_at`, for a test to see that a file that stands is read once.
    static READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn stamp_of(path: &Path) -> Option<Stamp> {
    let meta = std::fs::metadata(path).ok()?;
    Some(Stamp { len: meta.len(), written: meta.modified().ok()? })
}

/// The history in the file, read again only when the file is not as it stood when it was last read. The stamp is taken before the file is read, so a file that is
/// written in between is read again at the next ask, and a stale answer is never the one that is kept.
fn looked_at(path: &Path) -> Vec<Run> {
    looked_through(path, try_load)
}

/// `looked_at`, with what reads the file given, so that a test makes it fail as a disk does.
fn looked_through(path: &Path, reading: impl FnOnce(&Path) -> std::io::Result<Vec<Run>>) -> Vec<Run> {
    let stamp = stamp_of(path);
    let mut kept = READ.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let kept = kept.get_or_insert_with(Default::default);
    if let (Some(stamp), Some((was, runs))) = (stamp, kept.get(path))
        && *was == stamp
    {
        return runs.clone();
    }
    #[cfg(test)]
    READS.with(|reads| reads.set(reads.get() + 1));
    let runs = match remembered(reading(path)) {
        Ok(runs) => runs,
        // The disk would not give the file just now. What was read of it before is what is told (none, where nothing was), and nothing of this look is kept: a file that stands as it
        // does would otherwise have no runs for every ask until it changed, which may be a day.
        Err(_) => return kept.get(path).map(|(_, runs)| runs.clone()).unwrap_or_default(),
    };
    match stamp.filter(|stamp| stamp.written.elapsed().is_ok_and(|age| age >= STOOD)) {
        Some(stamp) => {
            kept.insert(path.to_path_buf(), (stamp, runs.clone()));
        }
        None => {
            kept.remove(path);
        }
    }
    runs
}

/// The history after the person has read `ids`: for a window that keeps the history in memory and writes it back
/// with `mark_read`.
pub fn with_read(history: &[Run], ids: &[u64]) -> Vec<Run> {
    history
        .iter()
        .cloned()
        .map(|mut run| {
            run.read |= ids.contains(&run.id);
            run
        })
        .collect()
}

#[cfg(test)]
mod asked_tests;
#[cfg(test)]
mod files_tests;
#[cfg(test)]
mod link_tests;
#[cfg(test)]
mod instants_tests;
#[cfg(test)]
mod guard_tests;
#[cfg(test)]
mod blame_tests;
#[cfg(test)]
mod ending_tests;
#[cfg(test)]
mod started_by_tests;
#[cfg(test)]
mod cut_letter_tests;
#[cfg(test)]
mod lines_tests;
#[cfg(test)]
mod unread_tests;
#[cfg(test)]
mod sessions_tests;
#[cfg(test)]
mod saved_line_tests;
#[cfg(test)]
mod summary_tests;
#[cfg(test)]
mod spent_tests;

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt as _;

    fn run(id: u64, schedule: &str, status: Status, started: i64) -> Run {
        Run {
            id,
            schedule: schedule.into(),
            started,
            finished: status.over().then_some(started + 60),
            status,
            why: "schedule".into(),
            seats: vec![Seat { pane: 1 << 20, name: format!("{schedule}-{id}/review"), machine: None, watch: true }],
            note: None,
            read: false,
            finding: None,
            spent: None,
        }
    }

    fn file(name: &str) -> PathBuf {
        crate::testkit::scratch::fresh(&format!("runs-{name}")).join("history.jsonl")
    }

    #[test]
    fn a_run_is_kept_as_its_last_line_says() {
        let path = file("last");
        assert_eq!(load(&path), vec![], "no file is no history");
        let mut one = run(1, "nightly", Status::Running, 1000);
        record(&path, &one).unwrap();
        record(&path, &run(2, "tests", Status::Done, 2000)).unwrap();
        one.status = Status::Done;
        one.finished = Some(1100);
        record(&path, &one).unwrap();
        let runs = load(&path);
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0], one, "the change is the run, and the run keeps its place");
        assert_eq!(runs[1].schedule, "tests");
    }

    #[test]
    fn a_line_that_is_not_a_run_is_passed_over() {
        let path = file("junk");
        record(&path, &run(1, "a", Status::Done, 10)).unwrap();
        let mut file = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
        file.write_all(b"not json\n{\"id\": 3}\n\n{\"truncated\": ").unwrap();
        drop(file);
        assert_eq!(load(&path).len(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn the_file_is_the_users_alone() {
        let path = file("mode");
        record(&path, &run(1, "a", Status::Done, 10)).unwrap();
        let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&path), 0o600);
        tidy(&path).unwrap();
        assert_eq!(mode(&path), 0o600, "also the file that is written again");
    }

    #[test]
    fn only_the_newest_five_hundred_runs_are_kept() {
        let path = file("cap");
        for id in 1..=(MOST_RUNS as u64 + 40) {
            record(&path, &run(id, "every-minute", Status::Done, id as i64 * 60)).unwrap();
        }
        let runs = load(&path);
        assert_eq!(runs.len(), MOST_RUNS);
        assert_eq!(runs.first().unwrap().id, 41);
        assert_eq!(runs.last().unwrap().id, MOST_RUNS as u64 + 40);
    }

    #[test]
    fn a_file_that_has_grown_is_written_again_and_stays_small() {
        let path = file("tidy");
        let mut one = run(1, "x", Status::Running, 1);
        one.note = Some("n".repeat(2000));
        // Each change of one run is a line: the file grows past the limit and is made over.
        for round in 0..400 {
            one.read = round % 2 == 0;
            record(&path, &one).unwrap();
        }
        let size = std::fs::metadata(&path).unwrap().len();
        assert!(size < TIDY_BYTES + 4000, "the file is {size} bytes");
        assert_eq!(load(&path).len(), 1);
        let leftovers = std::fs::read_dir(path.parent().unwrap()).unwrap().count();
        assert_eq!(leftovers, 1, "no temporary file stays");
        tidy(&path).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap().lines().count(), 1, "a line for the run, whatever happened");
    }

    #[test]
    fn a_file_that_is_too_big_is_not_read() {
        let path = file("big");
        let file = std::fs::File::create(&path).unwrap();
        file.set_len(MOST_BYTES + 1).unwrap();
        assert_eq!(load(&path), vec![]);
    }

    #[test]
    fn reading_marks_a_run_once() {
        let path = file("read");
        record(&path, &run(1, "a", Status::Done, 10)).unwrap();
        record(&path, &run(2, "b", Status::Failed, 20)).unwrap();
        assert_eq!(mark_read(&path, &[1, 9]).unwrap(), 1);
        assert_eq!(mark_read(&path, &[1]).unwrap(), 0);
        let runs = load(&path);
        assert!(runs[0].read);
        assert!(!runs[1].read);
    }

    #[test]
    fn the_inbox_is_what_ended_unread_or_waits_on_the_person() {
        let mut history = vec![
            run(1, "old", Status::Done, 100),
            run(2, "running", Status::Running, 200),
            run(3, "asks", Status::NeedsYou, 300),
            run(4, "late", Status::TimedOut, 400),
            run(5, "skipped", Status::Skipped, 500),
            run(6, "broken", Status::Failed, 600),
            run(7, "seen", Status::Done, 700),
        ];
        history[0].finished = Some(5000);
        history[3].note = Some("still going after 60 minutes".into());
        history[5].note = Some("no seat came up".into());
        history[6].read = true;
        history[2].read = true;
        let items = inbox(&history);
        let names: Vec<_> = items.iter().map(|item| (item.schedule.as_str(), item.status)).collect();
        assert_eq!(
            names,
            [
                ("old", Status::Done),
                ("broken", Status::Failed),
                ("late", Status::TimedOut),
                ("asks", Status::NeedsYou)
            ],
            "newest news first, by when it ended; a question stays until it is answered"
        );
        assert_eq!(items[1].note.as_deref(), Some("no seat came up"));
        assert_eq!(items[0].seats[0].name, "old-1/review");
        assert!(inbox(&[]).is_empty());
    }

    #[test]
    fn the_news_is_the_runs_of_the_inbox_whole_and_in_the_order_of_the_history() {
        let mut history = vec![
            run(1, "a", Status::Done, 100),
            run(2, "b", Status::Running, 200),
            run(3, "c", Status::NeedsYou, 300),
            run(4, "d", Status::Skipped, 400),
            run(5, "e", Status::Failed, 500),
        ];
        history[4].note = Some("exit 3".into());
        history[0].read = true;
        let news = news(&history);
        assert_eq!(news.iter().map(|run| run.id).collect::<Vec<_>>(), [3, 5]);
        assert_eq!(news[1].note.as_deref(), Some("exit 3"), "the run comes whole, with its note and seats");
        assert_eq!(news[1].seats.len(), 1);
        let items = inbox(&news);
        assert_eq!((items[0].started, items[0].finished), (500, Some(560)), "an item says how long the run took");
        assert_eq!(items[1].finished, None, "a run that waits on the person has not ended");
    }

    #[test]
    fn a_window_that_asks_is_given_the_news_or_all_of_it() {
        let path = file("asked");
        assert!(asked(&path, true).is_empty() && asked(&path, false).is_empty(), "no file, no runs");
        record(&path, &run(1, "a", Status::Done, 10)).unwrap();
        record(&path, &run(2, "b", Status::Failed, 20)).unwrap();
        mark_read(&path, &[1]).unwrap();
        assert_eq!(asked(&path, true).iter().map(|run| run.id).collect::<Vec<_>>(), [2]);
        assert_eq!(asked(&path, false).iter().map(|run| run.id).collect::<Vec<_>>(), [1, 2]);
    }

    #[test]
    fn marking_runs_read_while_the_scheduler_appends_loses_no_line() {
        let path = file("race");
        for id in 1..=30 {
            record(&path, &run(id, "x", Status::Done, id as i64)).unwrap();
        }
        let writer = {
            let path = path.clone();
            std::thread::spawn(move || {
                for id in 31..=90 {
                    record(&path, &run(id, "y", Status::Failed, id as i64)).unwrap();
                }
            })
        };
        for id in 1..=30 {
            assert_eq!(mark_read(&path, &[id]).unwrap(), 1);
        }
        writer.join().unwrap();
        let runs = load(&path);
        assert_eq!(runs.len(), 90, "every run is there");
        assert!(runs.iter().take(30).all(|run| run.read), "and those that were read are read");
        assert!(runs.iter().skip(30).all(|run| !run.read));
    }

    #[test]
    fn reading_empties_the_inbox_of_what_was_read() {
        let history = vec![run(1, "a", Status::Done, 10), run(2, "b", Status::Failed, 20)];
        assert_eq!(inbox(&history).len(), 2);
        let after = with_read(&history, &[2]);
        let items = inbox(&after);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].run, 1);
        assert!(inbox(&with_read(&history, &[1, 2])).is_empty());
    }
}
