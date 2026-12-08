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
        }
    }

    /// Nothing more happens to it.
    pub fn over(self) -> bool {
        !matches!(self, Status::Running | Status::NeedsYou)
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

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub id: u64,
    pub schedule: String,
    /// Seconds since 1970.
    pub started: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished: Option<i64>,
    pub status: Status,
    /// What started it: `schedule`, `catch-up`, `manual`, `file_changed`, `agent_done`, or what happened on GitHub to which pull request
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
}

impl Run {
    /// When the news of it happened: its end, or its start while it goes on.
    pub fn at(&self) -> i64 {
        self.finished.unwrap_or(self.started)
    }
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
pub fn load(path: &Path) -> Vec<Run> {
    let Ok(meta) = std::fs::metadata(path) else {
        return Vec::new();
    };
    if meta.len() > MOST_BYTES {
        return Vec::new();
    }
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut runs: Vec<Run> = Vec::new();
    // Where each run stands, by its id: a file that was not tidied holds a line for each thing that changed in each of thousands of runs, and a
    // look through the runs for every line is the square of that (a file of 10 MB took a second).
    let mut places: std::collections::HashMap<u64, usize> = std::collections::HashMap::new();
    for run in text.lines().filter_map(|line| serde_json::from_str::<Run>(line).ok()).filter(|run| is_a_time(run.started) && run.finished.is_none_or(is_a_time)) {
        match places.get(&run.id) {
            Some(&at) => runs[at] = run,
            None => {
                places.insert(run.id, runs.len());
                runs.push(run);
            }
        }
    }
    runs.sort_by_key(|run| run.id);
    if runs.len() > MOST_RUNS {
        runs.drain(..runs.len() - MOST_RUNS);
    }
    runs
}

/// Writes a line for the run: its start, or what changed. The file is the user's alone (0600).
pub fn record(path: &Path, run: &Run) -> std::io::Result<()> {
    let _held = writing();
    append(path, run)
}

fn append(path: &Path, run: &Run) -> std::io::Result<()> {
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
        write_whole(path, &load(path))?;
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
    for mut run in load(path) {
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

/// Whether a run is news for the person: it is over and not read yet, or it waits on the person (then it is news until
/// answered, read or not). Skipped runs are not news.
pub fn is_news(run: &Run) -> bool {
    match run.status {
        Status::NeedsYou => true,
        Status::Done | Status::Failed | Status::TimedOut => !run.read,
        Status::Running | Status::Skipped => false,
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
    let runs = load(path);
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
