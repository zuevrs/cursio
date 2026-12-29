//! How fast git answers in the person's projects, kept in memory and nowhere else, so that Settings can say in one quiet line that it is slow. On Windows an antivirus that scans every file a
//! program opens, or a project that is not on a Dev Drive, can make git several times slower than the work needs; a person who sees the Changes panel lag has no way to know it from the program.
//! Only the calls that are made anyway are timed (the status of git, which the Changes panel and the branch chip ask again and again), and each is weighed against what a project of its size
//! takes, so that a big project that is slow because it is big says nothing. Nothing is started to measure, nothing is written, and the antivirus is never touched.
//!
//! The numbers below are an estimate of what git needs on a warm machine with nothing in the way: they have not been calibrated against a Windows computer, and `SLOW_BY` is wide so that a
//! number that is off by a half still says nothing of a machine that is fine.

use std::collections::VecDeque;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// What git needs to start and read its configuration, in milliseconds, before it looks at a file.
const START_MS: f64 = 60.0;

/// What git needs for each entry of the index, in microseconds, to ask the file system whether the file has changed.
const PER_ENTRY_US: f64 = 20.0;

/// How many times what a call needs, as the middle of the last few, it takes to be called slow.
const SLOW_BY: f64 = 3.0;

/// A call whose middle is quicker than this is never called slow, however much quicker than that it should have been: nobody feels it.
const FELT_MS: f64 = 400.0;

/// How many of the last calls are kept, and how many of them there must be before anything is said: the first call after a start reads a folder that is not in the cache yet, and one slow
/// call among the fast ones says nothing.
const KEPT: usize = 9;
const ENOUGH: usize = 5;

/// One call of git's status: how long it took, and how many entries the index of the project had.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub took_ms: f64,
    pub entries: u64,
}

impl Sample {
    /// What a call needs in a project of this size, in milliseconds.
    pub fn expected_ms(&self) -> f64 {
        START_MS + self.entries as f64 * PER_ENTRY_US / 1000.0
    }

    fn times(&self) -> f64 {
        self.took_ms / self.expected_ms()
    }
}

/// By how many times git is slower than it needs to be, if the last calls say it is slow enough for a line in Settings: none while there are too few of them, while the middle of them was
/// not felt, and while the middle of them is within `SLOW_BY` of what they needed.
pub fn slow_by(samples: &[Sample]) -> Option<f64> {
    if samples.len() < ENOUGH {
        return None;
    }
    let middle = |mut values: Vec<f64>| {
        values.sort_by(f64::total_cmp);
        values[values.len() / 2]
    };
    let times = middle(samples.iter().map(Sample::times).collect());
    let took = middle(samples.iter().map(|sample| sample.took_ms).collect());
    (times >= SLOW_BY && took >= FELT_MS).then_some(times)
}

/// The last calls.
#[derive(Default)]
struct Pace {
    samples: VecDeque<Sample>,
}

impl Pace {
    fn see(&mut self, sample: Sample) {
        if self.samples.len() == KEPT {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
    }

    fn slow_by(&self) -> Option<f64> {
        let samples: Vec<Sample> = self.samples.iter().copied().collect();
        slow_by(&samples)
    }
}

static PACE: Mutex<Pace> = Mutex::new(Pace { samples: VecDeque::new() });

/// A call of git's status in `root` took `took` and was answered. Calls that failed, and projects whose index cannot be read (no commit yet, a folder inside another that holds the
/// repository), are no sample.
pub fn seen(root: &Path, took: Duration) {
    let Some(entries) = entries_of(root) else { return };
    let sample = Sample { took_ms: took.as_secs_f64() * 1000.0, entries: u64::from(entries) };
    PACE.lock().unwrap_or_else(PoisonError::into_inner).see(sample);
    #[cfg(any(test, test_support))]
    SEEN_HERE.with(|count| count.set(count.get() + 1));
}

#[cfg(any(test, test_support))]
thread_local! {
    /// How many calls this thread has handed to `seen` that became a sample: what a test of the caller reads, since the tracker itself is shared by every thread.
    static SEEN_HERE: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// How many samples this thread has given the tracker.
#[cfg(any(test, test_support))]
pub fn seen_here() -> u32 {
    SEEN_HERE.with(std::cell::Cell::get)
}

/// By how many times git is slower than it needs to be in the person's projects, if it is by enough to say so. A test is told what to answer (`tell`) and never reads what other tests saw.
pub fn slow() -> Option<f64> {
    if cfg!(any(test, test_support)) {
        return TOLD.with(std::cell::Cell::get);
    }
    if let Some(told) = stand_in() {
        return Some(told);
    }
    PACE.lock().unwrap_or_else(PoisonError::into_inner).slow_by()
}

thread_local! {
    /// What a test says the answer of `slow` is: none until it says.
    static TOLD: std::cell::Cell<Option<f64>> = const { std::cell::Cell::new(None) };
}

/// Tells this thread what `slow` answers (`None`: git is not slow).
#[cfg(any(test, test_support))]
pub fn tell(slow: Option<f64>) {
    TOLD.with(|told| told.set(slow));
}

/// What a scripted run says in `CURSIO_PACE_STANDIN`, if it says anything: that git is that many times slower than it needs to be, and that the line is drawn on any system, so that a picture of
/// the line is made on a Mac. Only the build that the scripts use reads it; the one that ships never does.
fn stand_in() -> Option<f64> {
    use std::env::var;
    if !crate::flavour::offscreen() {
        return None;
    }
    var("CURSIO_PACE_STANDIN").ok()?.trim().parse().ok().filter(|times: &f64| *times > 0.0)
}

/// Whether the line is drawn on a system that is not Windows too: a scripted run that says by `CURSIO_PACE_STANDIN` how slow git is.
pub fn drawn_anywhere() -> bool {
    stand_in().is_some()
}

/// The path of the index of the project: the folder of git, or, where `.git` is a file (a worktree, a submodule), the folder that the file names.
fn index_of(root: &Path) -> Option<PathBuf> {
    let dot = root.join(".git");
    if dot.is_dir() {
        return Some(dot.join("index"));
    }
    let said = crate::os_fs::read_note(&dot)?;
    let named = Path::new(said.lines().next()?.trim().strip_prefix("gitdir:")?.trim());
    Some(if named.is_absolute() { named.join("index") } else { root.join(named).join("index") })
}

/// How many entries the index has, from its first twelve bytes: `DIRC`, the version and the count, each of four bytes, the last two as big-endian numbers.
fn entries_in(header: &[u8]) -> Option<u32> {
    (header.len() >= 12 && header.starts_with(b"DIRC")).then(|| u32::from_be_bytes([header[8], header[9], header[10], header[11]]))
}

fn entries_of(root: &Path) -> Option<u32> {
    let mut header = [0_u8; 12];
    // The index stands where the `.git` file of the folder says, which is whatever the folder's maker wrote: a pipe in its place is not opened, for the open would wait for a writer.
    let index = index_of(root)?;
    if !std::fs::metadata(&index).ok()?.is_file() {
        return None;
    }
    std::fs::File::open(index).ok()?.read_exact(&mut header).ok()?;
    entries_in(&header)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(took_ms: f64, entries: u64) -> Sample {
        Sample { took_ms, entries }
    }

    #[test]
    fn what_a_call_needs_grows_with_the_entries_of_the_index() {
        assert_eq!(sample(0.0, 0).expected_ms(), START_MS);
        assert_eq!(sample(0.0, 10_000).expected_ms(), START_MS + 200.0);
        assert!(sample(0.0, 50_000).expected_ms() > sample(0.0, 5_000).expected_ms() * 5.0);
    }

    #[test]
    fn git_is_slow_when_the_middle_of_the_last_calls_took_three_times_what_they_needed_and_was_felt() {
        // A project of 10,000 entries needs about 260 ms: 1.2 s is four and a half times that.
        let slow = [sample(1_200.0, 10_000); ENOUGH];
        let by = slow_by(&slow).expect("slow");
        assert!((by - 1_200.0 / 260.0).abs() < 1e-9, "{by}");
        // The same time in a project of 50,000 entries, which needs a second, is not slow.
        assert_eq!(slow_by(&[sample(1_200.0, 50_000); ENOUGH]), None);
        // Four or fewer calls say nothing, however slow.
        assert_eq!(slow_by(&[sample(9_000.0, 100); ENOUGH - 1]), None);
        assert_eq!(slow_by(&[]), None);
    }

    #[test]
    fn a_call_that_nobody_felt_and_a_few_slow_ones_among_fast_calls_are_not_slow() {
        // Three times what it needs, but 200 ms: nobody feels it.
        assert_eq!(slow_by(&[sample(200.0, 0); 9]), None);
        // Two slow calls among seven that are fast: the middle is fast.
        let mut calls = vec![sample(80.0, 0); 7];
        calls.extend([sample(5_000.0, 0), sample(5_000.0, 0)]);
        assert_eq!(slow_by(&calls), None);
        // Five slow calls among nine make the middle slow.
        let mut calls = vec![sample(80.0, 0); 4];
        calls.extend([sample(5_000.0, 0); 5]);
        assert!(slow_by(&calls).is_some());
    }

    #[test]
    fn only_the_last_calls_are_kept_so_a_machine_that_was_slow_and_mended_says_so_no_more() {
        let mut pace = Pace::default();
        for _ in 0..20 {
            pace.see(sample(2_000.0, 0));
        }
        assert!(pace.slow_by().is_some());
        assert_eq!(pace.samples.len(), KEPT, "no more than the last few are kept");
        for _ in 0..KEPT {
            pace.see(sample(70.0, 0));
        }
        assert_eq!(pace.slow_by(), None, "the slow calls are all gone from the last nine");
    }

    #[test]
    fn the_count_of_entries_is_read_from_the_header_of_the_index() {
        let mut header = b"DIRC".to_vec();
        header.extend(2_u32.to_be_bytes());
        header.extend(31_337_u32.to_be_bytes());
        assert_eq!(entries_in(&header), Some(31_337));
        header.extend(b"more of the index follows");
        assert_eq!(entries_in(&header), Some(31_337), "what follows the header is not read");
        assert_eq!(entries_in(&header[..11]), None, "a header that is cut");
        assert_eq!(entries_in(b"NOPE\0\0\0\x02\0\0\0\x05"), None, "not an index");
        assert_eq!(entries_in(&[]), None);
    }

    #[test]
    fn the_index_is_in_the_folder_of_git_or_where_a_file_of_that_name_points() {
        let dir = std::env::temp_dir().join(format!("cursio-git-pace-{}-{:?}", std::process::id(), std::thread::current().id()));
        let _ = std::fs::remove_dir_all(&dir);
        let plain = dir.join("plain");
        std::fs::create_dir_all(plain.join(".git")).unwrap();
        assert_eq!(index_of(&plain), Some(plain.join(".git").join("index")));
        let linked = dir.join("linked");
        std::fs::create_dir_all(&linked).unwrap();
        std::fs::write(linked.join(".git"), "gitdir: ../main/.git/worktrees/linked\n").unwrap();
        assert_eq!(index_of(&linked), Some(linked.join("../main/.git/worktrees/linked").join("index")), "a relative folder is read from the project");
        let absolute = dir.join("absolute");
        std::fs::create_dir_all(&absolute).unwrap();
        std::fs::write(absolute.join(".git"), format!("gitdir: {}\n", plain.join(".git").display())).unwrap();
        assert_eq!(index_of(&absolute), Some(plain.join(".git").join("index")));
        let bare = dir.join("none");
        std::fs::create_dir_all(&bare).unwrap();
        assert_eq!(index_of(&bare), None, "a folder that git has no part in");
        std::fs::write(bare.join(".git"), "not a pointer").unwrap();
        assert_eq!(index_of(&bare), None, "a file of that name that points nowhere");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_test_is_told_what_to_answer_and_reads_nothing_that_other_tests_saw() {
        assert_eq!(slow(), None);
        tell(Some(4.5));
        assert_eq!(slow(), Some(4.5));
        tell(None);
        assert_eq!(slow(), None);
    }
}
