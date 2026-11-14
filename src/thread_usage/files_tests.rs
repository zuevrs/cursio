//! What Thread usage keeps on disk (`thread-usage.json`), when the file is not what a write leaves: a file that was cut half way, or
//! one of another shape, is kept beside the new one and not thrown away by the record that comes next.

use super::*;
use crate::sessions::{Product, Usage};
use std::time::{Duration, Instant};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-thread-usage-files-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn record(dir: &Path, session: &str) {
    let usage = Usage { fresh: 10, out: 1, cached: 0, ..Default::default() };
    record_in(dir, Product::Cursor, session, Path::new("/work"), None, usage, 0, &mut None, SystemTime::now());
}

#[test]
fn a_file_that_was_cut_half_way_or_is_of_another_shape_is_kept_beside_the_new_one() {
    for (name, unread) in [
        ("cut", "{\"records\": [{\"product\": \"cursor\", \"session\": \"s1\", \"cwd\": \"/work\", \"day\": 20000, \"at\": 1, \"usage\": {\"fresh\": 5"),
        ("shape", "{\"records\": 5, \"baselines\": \"none\"}"),
        ("text", "not json at all"),
    ] {
        let dir = folder(name);
        let file = dir.join(FILE_NAME);
        fs::write(&file, unread).unwrap();
        record(&dir, "s2");
        assert_eq!(fs::read_to_string(dir.join("thread-usage.json.bad")).unwrap_or_default(), unread, "{name}: what could not be read was thrown away");
        assert!(fs::read_to_string(&file).unwrap().contains("s2"), "{name}: the record is kept");
        let _ = fs::remove_dir_all(&dir);
    }
}

#[cfg(unix)]
#[test]
fn what_could_not_be_read_is_kept_for_the_person_alone_and_is_on_the_disk_before_the_record_takes_its_place() {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    let dir = folder("kept-private");
    let file = dir.join(FILE_NAME);
    fs::write(&file, "not json at all").unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
    let before = crate::atomic_file::kit::synced_here();
    record(&dir, "s1");
    let copy = dir.join("thread-usage.json.bad");
    assert_eq!(fs::read_to_string(&copy).unwrap(), "not json at all");
    assert_eq!(fs::metadata(&copy).unwrap().permissions().mode() & 0o777, 0o600, "the copy is the person's alone, whoever could read the file");
    assert_eq!(crate::atomic_file::kit::synced_here() - before, 2, "the copy and then the record are each on the disk once, in that order");
    let _ = fs::remove_dir_all(&dir);
}

/// How many threads of one process record into one folder at once, and how many times each.
const WRITERS: usize = 6;
const ROUNDS: usize = 4;

/// How long a writer waits for the turn of a folder before it goes on without one: `install::HOLD_WAIT`, which is not visible from here.
const GIVES_UP_AFTER: Duration = Duration::from_secs(5);

/// What one run of `WRITERS` threads that each record `rounds` times (`ROUNDS`, or fewer on a slow disk) into a folder of their own came to.
struct AtOnce {
    /// How many records the file holds at the end.
    kept: usize,
    /// The longest that one call of `record` took, and the thread that made it.
    longest: (Duration, usize),
}

impl AtOnce {
    /// Whether a call waited as long as the lock waits: then a thread may have gone on with no turn, which is what the lock does for a holder that hung.
    fn a_thread_waited_out_the_turn(&self) -> bool {
        self.longest.0 >= GIVES_UP_AFTER
    }
}

fn at_once(name: &str, rounds: usize) -> AtOnce {
    let dir = folder(name);
    let threads: Vec<_> = (0..WRITERS)
        .map(|who| {
            let dir = dir.clone();
            std::thread::spawn(move || {
                let mut longest = Duration::ZERO;
                for round in 0..rounds {
                    let began = Instant::now();
                    record(&dir, &format!("t{who}-{round}"));
                    longest = longest.max(began.elapsed());
                }
                (longest, who)
            })
        })
        .collect();
    let longest = threads.into_iter().map(|thread| thread.join().unwrap()).max().unwrap_or_default();
    let store: Store = serde_json::from_str(&fs::read_to_string(dir.join(FILE_NAME)).unwrap()).unwrap();
    let _ = fs::remove_dir_all(&dir);
    AtOnce { kept: store.records.len(), longest }
}

#[test]
fn threads_that_record_at_once_lose_none_of_what_they_record() {
    // b923. The turn of the folder (`install::hold`) is a lock that a writer polls for every 2 ms and gives up on after 5 s, the designed answer to a holder that
    // hung: it goes on with no turn and its record may be erased. The lock is not fair either (a thread that has just let go asks again before the others have slept),
    // so the last thread to get a turn waits for the writes of all the others, and every write waits for the disk. At the gate's load (95, ten shards) 72 writes took
    // over 5 s once, and 48 copies of the old test at once on a Mac mini lost two or three records in 44 runs of 48. So the run is small (24 writes), and a run that
    // lost records while a call waited as long as the lock does is the lock's fallback and no verdict on it: it is run once more. A loss with no such wait is a fault.
    // On a disk that takes half a second to write a file (a Windows where a program looks at every file that is opened) even 24 writes outlast the lock, again and
    // again: then the run that is made after that has half the rounds, down to one each (6 writes), and a loss in that one is a fault as well.
    let mut rounds = ROUNDS;
    let mut run = at_once("threads", rounds);
    for next in [ROUNDS, ROUNDS / 2, 1] {
        if run.kept == WRITERS * rounds || !run.a_thread_waited_out_the_turn() {
            break;
        }
        rounds = next;
        run = at_once("threads", rounds);
    }
    assert_eq!(
        run.kept,
        WRITERS * rounds,
        "a thread's record was erased by another's save ({rounds} rounds of {WRITERS} threads; the longest call was thread {}'s, {:?}; the lock gives up after {GIVES_UP_AFTER:?})",
        run.longest.1,
        run.longest.0
    );
}

#[test]
fn a_file_that_is_read_is_not_copied_and_a_record_is_added_to_it() {
    let dir = folder("whole");
    record(&dir, "s1");
    record(&dir, "s2");
    let text = fs::read_to_string(dir.join(FILE_NAME)).unwrap();
    assert!(text.contains("s1") && text.contains("s2"), "{text}");
    assert!(!dir.join("thread-usage.json.bad").exists());
    let _ = fs::remove_dir_all(&dir);
}
