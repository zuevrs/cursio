//! What a Task cost, read from the record of the Threads that worked in its folder (b1721): the folder and the folders inside it, the last 35 days of the record, and no folder that only begins
//! with the same letters.

use super::*;
use crate::sessions::{Product, Usage};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-thread-usage-task-cost-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn record(dir: &Path, session: &str, cwd: &Path, cost: u64, now: SystemTime) {
    let usage = Usage { fresh: 10, out: 1, cached: 0, ..Default::default() };
    record_in(dir, Product::Cursor, session, cwd, None, usage, cost, &mut None, now);
}

#[test]
fn what_the_threads_of_a_folder_and_of_the_folders_in_it_cost_is_summed() {
    let dir = folder("sum");
    let now = SystemTime::now();
    let task = Path::new("/work/task-a");
    record(&dir, "s1", task, 2_000_000_000, now);
    record(&dir, "s2", &task.join("src"), 1_500_000_000, now);
    record(&dir, "s3", Path::new("/work/task-ab"), 9_000_000_000, now);
    record(&dir, "s4", Path::new("/work"), 7_000_000_000, now);
    assert_eq!(cost_nanos_in_dir(&dir, task, now), 3_500_000_000, "the Thread in the folder and the one in its `src`, not the folder that begins with the same letters and not the one above");
    assert_eq!(cost_nanos_in_dir(&dir, Path::new("/work/task-ab"), now), 9_000_000_000);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn what_was_recorded_more_than_the_file_keeps_is_not_counted() {
    let dir = folder("old");
    let now = SystemTime::now();
    let task = Path::new("/work/task-a");
    record(&dir, "s1", task, 2_000_000_000, now);
    // Recorded last, and long ago: the file keeps it, a read of today leaves it out.
    record(&dir, "s2", task, 4_000_000_000, now - Duration::from_secs(40 * 86_400));
    assert_eq!(cost_nanos_in_dir(&dir, task, now), 2_000_000_000);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_folder_with_no_record_and_a_place_with_no_file_cost_nothing() {
    let dir = folder("none");
    let now = SystemTime::now();
    record(&dir, "s1", Path::new("/work/task-a"), 2_000_000_000, now);
    assert_eq!(cost_nanos_in_dir(&dir, Path::new("/work/task-b"), now), 0);
    assert_eq!(cost_nanos_in_dir(&dir.join("not-there"), Path::new("/work/task-a"), now), 0);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_session_that_says_nothing_of_its_cost_adds_nothing() {
    let dir = folder("free");
    let now = SystemTime::now();
    record(&dir, "s1", Path::new("/work/task-a"), 0, now);
    assert_eq!(cost_nanos_in_dir(&dir, Path::new("/work/task-a"), now), 0, "tokens were recorded, no price: the budget does not count it");
    let _ = fs::remove_dir_all(&dir);
}
