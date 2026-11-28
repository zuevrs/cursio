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

/// Whether a folder is inside the Task's is the rule of `os_fs::is_within`, the same for every place that asks it: where it says that a folder written in other letters is the Task's (a system that
/// does not tell letters by their case), the Thread recorded there is counted, and where it says no it is not. The test asks the rule about each place and adds up what it says, so it holds on
/// every system and says nothing of any one of them; what is the same on all (the folder, a folder in it, one that only begins with the same letters, the one above) is held as it is.
#[test]
fn a_thread_is_counted_where_the_rule_of_the_system_says_its_folder_is_inside_the_tasks() {
    let dir = folder("rule");
    let now = SystemTime::now();
    let task = Path::new("/work/task-a");
    let places = [task.to_path_buf(), task.join("src"), PathBuf::from("/work/TASK-A"), PathBuf::from("/work/TASK-A/src"), PathBuf::from("/work/task-ab"), PathBuf::from("/work")];
    let mut told = 0u64;
    for (n, place) in places.iter().enumerate() {
        // Each Thread costs a bit of its own, so that the sum says which of them were counted.
        let cost = 1u64 << n;
        record(&dir, &format!("s{n}"), place, cost, now);
        if crate::os_fs::is_within(place, task) {
            told += cost;
        }
    }
    assert_eq!(cost_nanos_in_dir(&dir, task, now), told, "a Thread counts when `is_within` says its folder is in the Task's, and no other does");
    assert_eq!(told & 0b11, 0b11, "the folder and the one in it are the Task's on every system");
    assert_eq!(told & 0b11_0000, 0, "a folder that only begins with the same letters, and the one above, are not");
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
