//! Whether a build that was put on this computer has had a window that worked.
//!
//! A new build that cannot get as far as a window (a plugin that hangs it, a layout that crashes it while it is restored) leaves a person with an app that does not open and nothing to
//! say why. Each start of a build that has not worked yet is written down BEFORE anything of the person's is loaded (plugins, tabs, the layout), and the line is taken out again when the
//! window has stood and kept drawing for a while. The third start of a build whose two before it left their line is not made at once: the person is offered a way out first
//! (`recovery`), and nothing is changed for them.
//!
//! What counts and what does not:
//! - a build is counted from its first start until a window of it has worked once; a build that has worked is never on trial again (`Record::healthy` names it);
//! - a start that the person ends by choice (Quit, the close button, a restart to update) is taken back, so a person who looks and leaves has failed nothing;
//! - a second window that is opened while the first still starts or runs is not a start (the first one's process is asked after), and neither is a window on a home of its own
//!   (`CURSIO_HOME`: a trial of a build beside the person's), a safe start (`CURSIO_SAFE`), a test or a scripted run, or a program of the command line, which never comes here.
//!
//! The record is one small file in the data folder, written whole or not at all (`atomic_file`). A file that cannot be read says nothing, so that a damaged file never holds a person back,
//! and one that cannot be written counts nothing.

use crate::os_process::Pid;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// How many starts of a build in a row that did not get to a working window make the next start offer a way out before it loads anything.
pub(crate) const FAILED_STARTS: u32 = 2;

/// How long a window must have stood, and its program kept turning, before its build counts as working. A window that is up and then killed in the first seconds is what a
/// start that failed looks like, so the time is a little longer than the time a person takes to look at a window and leave it.
pub(crate) const HEALTHY_AFTER: Duration = Duration::from_secs(20);

/// The file in the data folder.
const FILE: &str = "launches";

/// The most letters of a build that the file keeps: a build is a short hash, and one that a person set in `CURSIO_BUILD` may be anything.
const BUILD_LETTERS: usize = 64;

/// What the file says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Record {
    /// The build that last had a window that worked.
    pub(crate) healthy: Option<String>,
    /// The build whose starts are counted.
    pub(crate) trying: Option<String>,
    /// How many starts of that build began and have been neither shown to work nor ended by the person.
    pub(crate) attempts: u32,
    /// The process of the latest counted start.
    pub(crate) pid: Pid,
}

impl Record {
    /// What a file says; a line that is not understood is left out, so a file that was cut or changed by hand says less and never more.
    pub(crate) fn parse(text: &str) -> Record {
        let mut record = Record::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once(' ') else { continue };
            let value = value.trim();
            match key {
                "healthy" => record.healthy = token_of(value),
                "trying" => record.trying = token_of(value),
                "attempts" => record.attempts = value.parse().unwrap_or(0),
                "pid" => record.pid = value.parse().unwrap_or(0),
                _ => {}
            }
        }
        // Counts without the build they belong to are of nothing.
        if record.trying.is_none() {
            record.attempts = 0;
            record.pid = 0;
        }
        record
    }

    /// The text of the file.
    pub(crate) fn text(&self) -> String {
        let mut text = String::new();
        if let Some(build) = &self.healthy {
            text.push_str(&format!("healthy {build}\n"));
        }
        if let Some(build) = &self.trying {
            text.push_str(&format!("trying {build}\nattempts {}\npid {}\n", self.attempts, self.pid));
        }
        text
    }
}

/// A build as the file keeps it: letters, digits and `. _ + -`, no more than `BUILD_LETTERS` of them; the rest of a name is written as `_`. Two builds of the same name are one build.
pub(crate) fn token(build: &str) -> String {
    crate::graphemes::head(build, BUILD_LETTERS)
        .chars()
        .map(|letter| if letter.is_ascii_alphanumeric() || matches!(letter, '.' | '_' | '+' | '-') { letter } else { '_' })
        .collect()
}

/// A build read back from the file: none for a word that is no token (empty, or with a letter that `token` never writes).
fn token_of(word: &str) -> Option<String> {
    (!word.is_empty() && token(word) == word).then(|| word.to_string())
}

/// What a start does to the record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// Nothing is counted and nothing is written: the build has worked before, or another window of it is starting or running.
    Leave,
    /// The start is counted: this is the record to write.
    Count(Record),
    /// The starts before this one did not get far enough: a way out is offered before anything is loaded. The offer is not a start and counts none.
    Offer { failed: u32 },
}

/// What the start of `build` by the process `own` does, from the record. `runs` says whether a process is still there.
pub(crate) fn begin_step(record: &Record, build: &str, own: Pid, runs: impl Fn(Pid) -> bool) -> Step {
    if record.healthy.as_deref() == Some(build) {
        return Step::Leave;
    }
    let counted = record.trying.as_deref() == Some(build) && record.attempts > 0;
    // The window that began the latest count is still there: this is a second window, opened while the first starts or runs, and what it finds is the first one's.
    if counted && record.pid != own && record.pid > 0 && runs(record.pid) {
        return Step::Leave;
    }
    let before = if counted { record.attempts } else { 0 };
    if before >= FAILED_STARTS {
        return Step::Offer { failed: before };
    }
    Step::Count(counting(record, build, own, before))
}

/// The record with one more start of `build` by `own`, after `before` of them.
fn counting(record: &Record, build: &str, own: Pid, before: u32) -> Record {
    Record { healthy: record.healthy.clone(), trying: Some(build.to_string()), attempts: before.saturating_add(1), pid: own }
}

/// What a window that has worked does to the record: the build is named as working and its starts are no longer counted. None where the record says it already.
pub(crate) fn healthy_step(record: &Record, build: &str) -> Option<Record> {
    let said = Record { healthy: Some(build.to_string()), trying: None, attempts: 0, pid: 0 };
    (*record != said).then_some(said)
}

/// What the end of a window by the person's choice does: the start that `own` counted is taken back. None where it counted none (a start of another process, or one that was counted as
/// working since).
pub(crate) fn quit_step(record: &Record, build: &str, own: Pid) -> Option<Record> {
    if record.trying.as_deref() != Some(build) || record.pid != own || record.attempts == 0 {
        return None;
    }
    let attempts = record.attempts - 1;
    Some(if attempts == 0 { Record { trying: None, pid: 0, attempts: 0, ..record.clone() } } else { Record { attempts, pid: 0, ..record.clone() } })
}

pub(crate) fn counts_this_start() -> bool {
    counted_run(crate::update_check::own_run(), std::env::var_os("CURSIO_HOME").is_some(), crate::plugin_host::is_safe_mode())
}

/// Whether this process is one whose starts are counted: a person's own window, on the person's own data folder, and not a safe start.
pub(crate) fn counted_run(own_run: bool, home_moved: bool, safe: bool) -> bool {
    own_run && !home_moved && !safe
}

/// The file: the data folder's `launches`.
pub(crate) fn path() -> PathBuf {
    crate::config::data_dir().join(FILE)
}

/// What the file at `path` says; a file that is not there or cannot be read says nothing.
pub(crate) fn read_at(path: &Path) -> Record {
    crate::os_fs::read_text_up_to(path, 4096).map(|text| Record::parse(&text)).unwrap_or_default()
}

/// Writes the record whole, or leaves the file as it was.
pub(crate) fn write_at(path: &Path, record: &Record) -> std::io::Result<()> {
    crate::atomic_file::write(path, record.text().as_bytes(), crate::atomic_file::Mode::Usual)
}

/// Whether this process wrote a start into the record: only such a process may say that its window worked or take its start back.
static COUNTED: AtomicBool = AtomicBool::new(false);

/// What the start of this window found.
pub(crate) enum Begin {
    /// Go on with the start. The start was counted unless it is one that is not.
    Normal,
    /// The builds's last starts did not get far enough: a way out is offered before anything is loaded.
    Offer(Offer),
}

/// What the offer is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Offer {
    /// How many starts of this build in a row did not get to a working window.
    pub(crate) failed: u32,
}

/// Only a counted, abandoned launch of this build since the switch is
/// evidence of failure. Read before begin overwrites the last process.
pub(crate) fn failed_since(switch: std::time::SystemTime) -> bool {
    let path = path();
    let record = read_at(&path);
    let written = written_time(&path);
    record.trying == Some(token(crate::build_stamp::build()))
        && record.attempts > 0
        && record.pid != 0
        && written.is_some_and(|time| std::time::UNIX_EPOCH.checked_add(time).is_some_and(|at| at >= switch))
        && !is_the_window(record.pid, written, crate::os_process::is_alive, began_time)
}

/// The first thing of a window's start, before the settings, the layout or a plugin is read: counts this start, or says that a way out is to be offered instead.
pub(crate) fn begin() -> Begin {
    if !counts_this_start() {
        return Begin::Normal;
    }
    begin_since_at(&path(), crate::build_stamp::build(), std::process::id() as Pid, |pid, written| is_the_window(pid, written, crate::os_process::is_alive, began_time))
}

/// Whether the process `pid` is the window that wrote the latest start into the record, which was written at `written` (the time since 1970 that the file says): it is there (`alive`), and it did not begin after that
/// (`began`, where the system says when). A Windows gives the number of a process that has ended to the next program that it starts, and soon: the number that a start which failed left in the record is
/// then a program that has nothing to do with it and that may stay for hours, and a start that took it for the first window that still goes counted nothing, as did each start after it until that
/// program ended, so that no way out was offered for a build that never got to a window. The two times are set side by side to the tick that the system keeps (100 ns on a Windows), so that a number that
/// a program took within the second of the line is told as well as one that it took a minute after it.
pub(crate) fn is_the_window(pid: Pid, written: Option<Duration>, alive: impl Fn(Pid) -> bool, began: impl Fn(Pid) -> Option<Duration>) -> bool {
    alive(pid) && !matches!((began(pid), written), (Some(started), Some(wrote)) if began_after(started, wrote))
}

/// Whether a program that began at `started` began after the line that was written at `wrote`. At the very tick of the line it did not: the two cannot be told apart, and the window that is there is believed, so
/// that a second window beside one that runs is never taken for the start of one that failed. A file system that keeps no part of a second (a FAT keeps two seconds) says the line at a whole second, and a program is
/// then after it only where it began in a later second, as every start was told before the ticks were.
fn began_after(started: Duration, wrote: Duration) -> bool {
    if wrote.subsec_nanos() == 0 { started.as_secs() > wrote.as_secs() } else { started > wrote }
}

/// When the process `pid` began, as the time since 1970 to the tick that the system keeps: none where the system will not say.
#[cfg(windows)]
fn began_time(pid: Pid) -> Option<Duration> {
    crate::procinfo::started_time(pid)
}

/// A Unix gives the number of a process that has ended to another one only after all the others have been given out, so it has no need to ask.
#[cfg(not(windows))]
fn began_time(_: Pid) -> Option<Duration> {
    None
}

/// When the file at `path` was last written, as the time since 1970 that the file system keeps: none for a file that is not there or whose time cannot be told.
fn written_time(path: &Path) -> Option<Duration> {
    let at = std::fs::metadata(path).and_then(|meta| meta.modified()).ok()?;
    at.duration_since(std::time::UNIX_EPOCH).ok()
}

/// `begin` for the file at `path`, this `build` and this process `own`, where what a test says of a process is only whether it is there: what a test gives its own.
#[cfg(test)]
pub(crate) fn begin_at(path: &Path, build: &str, own: Pid, runs: impl Fn(Pid) -> bool) -> Begin {
    begin_since_at(path, build, own, |pid, _| runs(pid))
}

/// `begin_at` where `runs` is asked after a process with the time at which the record was written: whether that process is the window that wrote it (`is_the_window`).
pub(crate) fn begin_since_at(path: &Path, build: &str, own: Pid, runs: impl Fn(Pid, Option<Duration>) -> bool) -> Begin {
    let build = token(build);
    let written = written_time(path);
    match begin_step(&read_at(path), &build, own, |pid| runs(pid, written)) {
        Step::Leave => Begin::Normal,
        Step::Count(next) => {
            // A record that cannot be written counts nothing: a person is never held back for a disk that refuses a small file.
            COUNTED.store(write_at(path, &next).is_ok(), Ordering::Relaxed);
            Begin::Normal
        }
        Step::Offer { failed } => Begin::Offer(Offer { failed }),
    }
}

/// The person looked at the offer and chose to start as usual: this start is counted although the ones before it failed, and the start goes on.
pub(crate) fn begin_anyway() {
    let home_moved = std::env::var_os("CURSIO_HOME").is_some();
    let safe = crate::plugin_host::is_safe_mode();
    if counted_run(crate::update_check::own_run(), home_moved, safe) {
        begin_anyway_at(&path(), crate::build_stamp::build(), std::process::id() as Pid);
    }
}

/// `begin_anyway` for the file at `path`.
pub(crate) fn begin_anyway_at(path: &Path, build: &str, own: Pid) {
    let build = token(build);
    let record = read_at(path);
    let before = if record.trying.as_deref() == Some(build.as_str()) { record.attempts } else { 0 };
    COUNTED.store(write_at(path, &counting(&record, &build, own, before)).is_ok(), Ordering::Relaxed);
}

/// The window has stood for `HEALTHY_AFTER` and its program still turns: the build has worked.
pub(crate) fn healthy() {
    if COUNTED.swap(false, Ordering::Relaxed) {
        healthy_at(&path(), crate::build_stamp::build());
    }
}

/// `healthy` for the file at `path`.
pub(crate) fn healthy_at(path: &Path, build: &str) {
    let build = token(build);
    if let Some(next) = healthy_step(&read_at(path), &build) {
        let _ = write_at(path, &next);
    }
}

/// The person ended the window (Quit, the close button, a restart to update): the start of this process is taken back. A window that worked has nothing to take back.
pub(crate) fn quit_by_choice() {
    if COUNTED.swap(false, Ordering::Relaxed) {
        quit_at(&path(), crate::build_stamp::build(), std::process::id() as Pid);
    }
}

/// `quit_by_choice` for the file at `path`.
pub(crate) fn quit_at(path: &Path, build: &str, own: Pid) {
    let build = token(build);
    if let Some(next) = quit_step(&read_at(path), &build, own) {
        let _ = write_at(path, &next);
    }
}

/// The build that the person went back to is not named as working any more, for the file at `path`: the build that was left did not get to a window, and what failed it may fail this one too, so the
/// starts of this one are counted as those of a build that was never seen to work, and a way out is offered when they do not get to a window either. The record as it was is given back so that it can be put
/// back where the going back is not done; none where no build was named as working, or the record could not be written: nothing has changed then.
pub(crate) fn unproven_at(path: &Path) -> Option<Record> {
    let record = read_at(path);
    record.healthy.as_ref()?;
    write_at(path, &Record { healthy: None, ..record.clone() }).ok()?;
    Some(record)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;

    const OWN: Pid = 4242;
    const OTHER: Pid = 4343;

    fn nobody(_: Pid) -> bool {
        false
    }

    fn everybody(_: Pid) -> bool {
        true
    }

    fn after(record: &Record, build: &str, own: Pid) -> Record {
        match begin_step(record, build, own, nobody) {
            Step::Count(next) => next,
            other => panic!("a start was to be counted: {other:?}"),
        }
    }

    #[test]
    fn a_new_build_is_counted_from_its_first_start() {
        let first = after(&Record::default(), "b1", OWN);
        assert_eq!(first, Record { healthy: None, trying: Some("b1".into()), attempts: 1, pid: OWN });
        let second = after(&first, "b1", OWN);
        assert_eq!((second.attempts, second.trying.as_deref()), (2, Some("b1")));
    }

    #[test]
    fn the_start_after_two_that_did_not_work_is_an_offer_and_counts_nothing() {
        let mut record = Record::default();
        for _ in 0..FAILED_STARTS {
            record = after(&record, "b1", OWN);
        }
        assert_eq!(begin_step(&record, "b1", OWN, nobody), Step::Offer { failed: FAILED_STARTS });
        // Asking again changes nothing in the record: the offer is shown as often as the person starts, until a window works.
        assert_eq!(begin_step(&record, "b1", OWN, nobody), Step::Offer { failed: FAILED_STARTS });
        assert_eq!(record.attempts, FAILED_STARTS);
    }

    #[test]
    fn a_single_start_that_failed_offers_nothing_and_a_killed_start_is_one_of_them() {
        let one = after(&Record::default(), "b1", OWN);
        assert!(matches!(begin_step(&one, "b1", OWN, nobody), Step::Count(Record { attempts: 2, .. })), "the second start is still a start");
    }

    #[test]
    fn another_build_starts_its_own_count_at_one_and_keeps_the_one_that_worked() {
        let record = Record { healthy: Some("a0".into()), trying: Some("b1".into()), attempts: 2, pid: OWN };
        let next = after(&record, "b2", OWN);
        assert_eq!(next, Record { healthy: Some("a0".into()), trying: Some("b2".into()), attempts: 1, pid: OWN });
    }

    #[test]
    fn a_build_that_has_worked_is_never_on_trial_again() {
        let record = Record { healthy: Some("b1".into()), trying: None, attempts: 0, pid: 0 };
        assert_eq!(begin_step(&record, "b1", OWN, nobody), Step::Leave);
        // Not even with counts that a damaged or an older file left beside the name.
        let odd = Record { healthy: Some("b1".into()), trying: Some("b1".into()), attempts: 5, pid: OTHER };
        assert_eq!(begin_step(&odd, "b1", OWN, nobody), Step::Leave);
    }

    #[test]
    fn a_window_opened_beside_one_that_still_starts_or_runs_is_not_a_start() {
        let record = after(&Record::default(), "b1", OTHER);
        assert_eq!(begin_step(&record, "b1", OWN, everybody), Step::Leave, "the first window's process is there");
        assert!(matches!(begin_step(&record, "b1", OWN, nobody), Step::Count(Record { attempts: 2, .. })), "its process is gone: it never got to a window");
        assert!(matches!(begin_step(&record, "b1", OTHER, everybody), Step::Count(_)), "the process that counted is this one: it is no second window");
    }

    #[test]
    fn a_second_window_never_turns_a_running_start_into_an_offer() {
        let mut record = Record::default();
        for _ in 0..FAILED_STARTS {
            record = after(&record, "b1", OTHER);
        }
        assert_eq!(begin_step(&record, "b1", OWN, everybody), Step::Leave);
        assert_eq!(begin_step(&record, "b1", OWN, nobody), Step::Offer { failed: FAILED_STARTS });
    }

    #[test]
    fn a_window_that_worked_names_its_build_and_clears_the_count() {
        let record = Record { healthy: Some("a0".into()), trying: Some("b1".into()), attempts: 2, pid: OWN };
        let worked = healthy_step(&record, "b1").expect("the record changes");
        assert_eq!(worked, Record { healthy: Some("b1".into()), trying: None, attempts: 0, pid: 0 });
        assert_eq!(healthy_step(&worked, "b1"), None, "nothing is written twice");
        assert_eq!(begin_step(&worked, "b1", OWN, nobody), Step::Leave);
        // The build after it is counted from one again.
        assert!(matches!(begin_step(&worked, "b2", OWN, nobody), Step::Count(Record { attempts: 1, .. })));
    }

    #[test]
    fn a_quit_by_choice_takes_back_the_start_of_its_own_process_only() {
        let record = after(&after(&Record::default(), "b1", OWN), "b1", OWN);
        let back = quit_step(&record, "b1", OWN).expect("its start is taken back");
        assert_eq!((back.attempts, back.trying.as_deref()), (1, Some("b1")));
        let none = quit_step(&back, "b1", OWN);
        assert_eq!(none, None, "the pid of a taken-back start is cleared, so a second quit takes nothing more");
        assert_eq!(quit_step(&record, "b1", OTHER), None, "the start of another process is its own");
        assert_eq!(quit_step(&record, "b2", OWN), None, "so is the start of another build");
        let one = after(&Record { healthy: Some("a0".into()), ..Record::default() }, "b1", OWN);
        assert_eq!(quit_step(&one, "b1", OWN), Some(Record { healthy: Some("a0".into()), trying: None, attempts: 0, pid: 0 }));
    }

    #[test]
    fn the_text_of_a_record_reads_back_and_a_file_that_was_cut_says_less() {
        let record = Record { healthy: Some("a0".into()), trying: Some("b1".into()), attempts: 2, pid: 77 };
        assert_eq!(Record::parse(&record.text()), record);
        assert_eq!(Record::parse(""), Record::default());
        assert_eq!(Record::parse("trying b1\nattempts 2\n").attempts, 2);
        // A number that is cut or a word that is no build is no number and no build.
        assert_eq!(Record::parse("trying b1\nattempts 2x\npid 9\n"), Record { trying: Some("b1".into()), attempts: 0, pid: 9, healthy: None });
        assert_eq!(Record::parse("trying b 1\nattempts 3\n"), Record::default(), "counts without a build are of nothing");
        assert_eq!(Record::parse("attempts 3\npid 4\n"), Record::default());
        assert_eq!(Record::parse("\u{0}\u{1}garbage\nhealthy\n"), Record::default());
    }

    #[test]
    fn a_build_is_a_token_that_cannot_lead_out_of_the_line() {
        assert_eq!(token("3a4f9c1"), "3a4f9c1");
        assert_eq!(token("a b\nc"), "a_b_c");
        assert_eq!(token(&"x".repeat(200)).len(), BUILD_LETTERS);
        assert_eq!(token("dev"), "dev");
    }

    #[test]
    fn only_a_persons_own_window_on_their_own_data_folder_is_counted() {
        assert!(counted_run(true, false, false));
        assert!(!counted_run(false, false, false), "a test or a scripted run");
        assert!(!counted_run(true, true, false), "a window on a home of its own is a trial of a build");
        assert!(!counted_run(true, false, true), "a safe start");
    }

    #[test]
    fn the_file_is_written_whole_read_back_and_a_missing_or_blocked_one_counts_nothing() {
        let scratch = Scratch::new("launch-record");
        let path = scratch.path().join("data").join(FILE);
        assert_eq!(read_at(&path), Record::default(), "no file is no record");
        assert!(matches!(begin_at(&path, "b1", OWN, nobody), Begin::Normal));
        assert_eq!(read_at(&path).attempts, 1);
        assert!(matches!(begin_at(&path, "b1", OWN, nobody), Begin::Normal));
        assert!(matches!(begin_at(&path, "b1", OWN, nobody), Begin::Offer(Offer { failed: 2 })));
        assert_eq!(read_at(&path).attempts, 2, "the offer counted no start");
        begin_anyway_at(&path, "b1", OWN);
        assert_eq!(read_at(&path).attempts, 3, "a start that was chosen anyway is counted");
        healthy_at(&path, "b1");
        assert_eq!(read_at(&path), Record { healthy: Some("b1".into()), trying: None, attempts: 0, pid: 0 });
        // A place that cannot hold the file (a folder where the file should be) is not an error for the start, and nothing is counted.
        let blocked = scratch.path().join("blocked");
        std::fs::create_dir_all(blocked.join(FILE)).unwrap();
        assert!(matches!(begin_at(&blocked.join(FILE), "b9", OWN, nobody), Begin::Normal));
        assert_eq!(read_at(&blocked.join(FILE)), Record::default());
    }

    #[test]
    fn a_start_that_was_cut_before_it_was_written_leaves_the_record_as_it_was() {
        let scratch = Scratch::new("launch-record-cut");
        let path = scratch.path().join(FILE);
        std::fs::create_dir_all(scratch.path()).unwrap();
        // What a power cut leaves of a write that was not atomic is half a line: it says less, and the offer never comes from what was not said.
        std::fs::write(&path, "trying b1\nattempts 2\npid 99").unwrap();
        assert_eq!(read_at(&path).attempts, 2, "a last line without its end is read as it stands");
        std::fs::write(&path, "trying b1\natte").unwrap();
        assert_eq!(read_at(&path).attempts, 0);
        assert!(matches!(begin_at(&path, "b1", OWN, nobody), Begin::Normal));
    }

    #[test]
    fn a_quit_by_choice_and_a_window_that_worked_write_through_the_file() {
        let scratch = Scratch::new("launch-record-quit");
        let path = scratch.path().join(FILE);
        assert!(matches!(begin_at(&path, "b1", OWN, nobody), Begin::Normal));
        quit_at(&path, "b1", OWN);
        assert_eq!(read_at(&path), Record::default(), "a person who looked and left failed nothing");
        assert!(matches!(begin_at(&path, "b1", OWN, nobody), Begin::Normal));
        assert!(matches!(begin_at(&path, "b1", OWN, nobody), Begin::Normal));
        quit_at(&path, "b1", OWN);
        assert_eq!(read_at(&path).attempts, 1);
    }

    /// What a system says of when a process began: at `at`, whatever its number.
    fn began_at(at: Option<Duration>) -> impl Fn(Pid) -> Option<Duration> {
        move |_| at
    }

    /// The time since 1970 that is `millis` thousandths of a second.
    fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    #[test]
    fn a_number_that_a_program_took_after_the_start_was_written_is_not_the_window_that_wrote_it() {
        // The line was written 300 ms into second 1000 by the window of OTHER.
        let wrote = Some(ms(1_000_300));
        assert!(is_the_window(OTHER, wrote, everybody, began_at(Some(ms(990_000)))), "it began before the line was written: it is the window that wrote it");
        assert!(is_the_window(OTHER, wrote, everybody, began_at(Some(ms(1_000_100)))), "it began in the same second, before the line: it is the window that wrote it, as a window that is slow to write is");
        assert!(is_the_window(OTHER, wrote, everybody, began_at(Some(ms(1_000_300)))), "at the very tick of the line the two cannot be told apart, and the window is believed, as it always was");
        assert!(!is_the_window(OTHER, wrote, everybody, began_at(Some(ms(1_000_301)))), "it began after the line, within the same second: that window is gone, and its number is another program's");
        assert!(!is_the_window(OTHER, wrote, everybody, began_at(Some(ms(1_001_000)))), "it began after, in another second: that window is gone, and its number is another program's");
        assert!(is_the_window(OTHER, wrote, everybody, began_at(None)), "a system that will not say when a process began is believed, as before");
        assert!(is_the_window(OTHER, None, everybody, began_at(Some(ms(5_000_000)))), "so is a file whose time cannot be told");
        assert!(!is_the_window(OTHER, wrote, nobody, began_at(Some(ms(990_000)))), "a program that is not there is no window, whenever it began");
        // A file system that keeps no part of a second says the line at a whole second (a FAT keeps two of them): a program that began within that second is believed, one that began after it is not.
        let whole = Some(ms(1_000_000));
        assert!(is_the_window(OTHER, whole, everybody, began_at(Some(ms(1_000_999)))), "within the second that the file says, the two cannot be told apart");
        assert!(!is_the_window(OTHER, whole, everybody, began_at(Some(ms(1_001_000)))), "a second after it, they can");
    }

    #[test]
    fn the_time_the_record_was_written_is_what_a_process_is_asked_about_and_a_taken_number_does_not_hide_a_failed_start() {
        let scratch = Scratch::new("launch-record-taken");
        let path = scratch.path().join(FILE);
        assert!(matches!(begin_since_at(&path, "b1", OTHER, |_, _| false), Begin::Normal));
        // Say that the line was written 300 ms into second 1000 (a file keeps the time that it is given).
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(std::time::UNIX_EPOCH + ms(1_000_300)).unwrap();
        let told = std::cell::Cell::new(None);
        let there = |pid: Pid, written: Option<Duration>| {
            told.set(written);
            is_the_window(pid, written, everybody, began_at(Some(ms(990_000))))
        };
        assert!(matches!(begin_since_at(&path, "b1", OWN, there), Begin::Normal));
        assert_eq!(told.get(), Some(ms(1_000_300)), "the process is asked about with the time at which the line was written, to the tick that the file keeps");
        assert_eq!(read_at(&path).attempts, 1, "the window that began before it is a first window that still goes: nothing is counted");
        // The window of OTHER has ended and its number is now a program that began a minute after the line was written, and stays.
        let taken = |pid: Pid, written: Option<Duration>| is_the_window(pid, written, everybody, began_at(Some(ms(1_060_000))));
        assert!(matches!(begin_since_at(&path, "b1", OWN, taken), Begin::Normal));
        assert_eq!(read_at(&path), Record { healthy: None, trying: Some("b1".into()), attempts: 2, pid: OWN }, "the start is counted: what answers to that number is not the window that wrote the line");
    }

    #[test]
    fn a_number_that_a_program_took_within_the_second_of_the_line_does_not_hide_a_failed_start_and_a_window_that_is_there_is_never_passed() {
        let scratch = Scratch::new("launch-record-same-second");
        let path = scratch.path().join(FILE);
        // The window of OTHER counted the second start that did not work and wrote its line 300 ms into second 1000.
        write_at(&path, &Record { healthy: None, trying: Some("b1".into()), attempts: FAILED_STARTS, pid: OTHER }).unwrap();
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(std::time::UNIX_EPOCH + ms(1_000_300)).unwrap();
        let before = read_at(&path);

        // That window is there and began 100 ms before it wrote the line, in the same second: it is the first window that still goes, a second one beside it is no start and is offered nothing, and nothing is written.
        let first = |pid: Pid, written: Option<Duration>| is_the_window(pid, written, everybody, began_at(Some(ms(1_000_200))));
        assert!(matches!(begin_since_at(&path, "b1", OWN, first), Begin::Normal));
        assert_eq!(read_at(&path), before);
        // So it is when it began at the very tick of the line.
        let same_tick = |pid: Pid, written: Option<Duration>| is_the_window(pid, written, everybody, began_at(Some(ms(1_000_300))));
        assert!(matches!(begin_since_at(&path, "b1", OWN, same_tick), Begin::Normal));
        assert_eq!(read_at(&path), before);

        // The window of OTHER ended without a window that worked, and a program that began 300 ms after the line was written, in the same second, was given its number and stays: that is no window of the build, and the
        // start that comes finds two that failed and is offered the way out, and counts none.
        let taken = |pid: Pid, written: Option<Duration>| is_the_window(pid, written, everybody, began_at(Some(ms(1_000_600))));
        assert!(matches!(begin_since_at(&path, "b1", OWN, taken), Begin::Offer(Offer { failed: FAILED_STARTS })));
        assert_eq!(read_at(&path), before, "the offer counted no start");
        // Where that program has ended as well the number is nobody's, and the way out is offered all the same.
        assert!(matches!(begin_since_at(&path, "b1", OWN, |pid, written| is_the_window(pid, written, nobody, began_at(None))), Begin::Offer(_)));
    }

    #[cfg(windows)]
    #[test]
    fn windows_tells_when_this_program_began_and_it_is_not_after_the_line_that_it_writes_now() {
        let own = std::process::id() as Pid;
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("a clock after 1970");
        assert!(is_the_window(own, Some(now + Duration::from_secs(1)), crate::os_process::is_alive, began_time), "a line that this program writes now is one that it is the window of");
        assert!(!is_the_window(own, Some(Duration::from_secs(1)), crate::os_process::is_alive, began_time), "a line written in 1970 was written before this program began");
        let began = began_time(own).expect("the system says when this program began");
        assert!(began > Duration::from_secs(1_700_000_000) && began <= now, "began {began:?}, now {now:?}: after 2023 and not to come, by the clock of the system");
        assert!(is_the_window(own, Some(began), crate::os_process::is_alive, began_time), "a line that was written at the very tick that this program began is believed");
    }

    #[cfg(windows)]
    #[test]
    fn the_line_that_this_program_writes_into_a_file_is_not_older_than_this_program_to_the_tick() {
        // The two clocks that a start sets side by side, the time that the disk keeps for a file and the time that the system keeps for a process, are the same clock: the window that writes its line is its own first window.
        let scratch = Scratch::new("launch-record-own-line");
        let path = scratch.path().join(FILE);
        let own = std::process::id() as Pid;
        write_at(&path, &Record { healthy: None, trying: Some("b1".into()), attempts: 1, pid: own }).unwrap();
        let written = written_time(&path).expect("the file has a time");
        assert!(
            is_the_window(own, Some(written), crate::os_process::is_alive, began_time),
            "this program began at {:?} and its line says {written:?}: the line is older than the program that wrote it",
            began_time(own)
        );
        assert!(matches!(begin_since_at(&path, "b1", OTHER, |pid, written| is_the_window(pid, written, crate::os_process::is_alive, began_time)), Begin::Normal));
        assert_eq!(read_at(&path).attempts, 1, "a window that begins beside this one counts nothing");
    }

    #[test]
    fn a_build_that_is_gone_back_to_is_no_longer_named_as_working_and_the_record_it_had_can_be_put_back() {
        let scratch = Scratch::new("launch-record-unproven");
        let path = scratch.path().join(FILE);
        assert_eq!(unproven_at(&path), None, "no file: no build is named as working, and nothing is written");
        assert!(!path.exists());
        let before = Record { healthy: Some("a0".into()), trying: Some("b1".into()), attempts: 2, pid: 77 };
        write_at(&path, &before).unwrap();
        assert_eq!(unproven_at(&path), Some(before.clone()), "the record as it was is what comes back");
        assert_eq!(read_at(&path), Record { healthy: None, ..before.clone() }, "the build is no longer named, and the count of the other build is left as it is");
        assert!(matches!(begin_at(&path, "a0", OWN, nobody), Begin::Normal));
        assert_eq!(read_at(&path), Record { healthy: None, trying: Some("a0".into()), attempts: 1, pid: OWN }, "the build that was gone back to is counted from one, as a build that was never seen to work is");
        assert_eq!(unproven_at(&path), None, "where no build is named as working there is nothing to change");
        write_at(&path, &before).unwrap();
        assert_eq!(read_at(&path), before, "and the record that was given back is the one that can be put back");
    }
}
