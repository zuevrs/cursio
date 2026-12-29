//! Whether what the file keeps was cut by its cap (`MAX_RECORDS`) and from which day what is told is whole: the Subscriptions page says so (`counted_from_in_dir`), so that a heavy month is not a number that is
//! silently short.

use super::*;
use crate::sessions::{Product, Usage};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-thread-usage-cut-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// The day of a moment on the clock of this computer, counted as the page counts its days.
fn day_of(at: SystemTime) -> i64 {
    let secs = i64::try_from(at.duration_since(UNIX_EPOCH).unwrap().as_secs()).unwrap();
    (secs + crate::sessions::utc_offset(at)).div_euclid(86_400)
}

/// `count` Threads, each of them recorded an hour after the one before and the last of them an hour before `now`.
fn record_hourly(dir: &Path, count: usize, now: SystemTime) -> Vec<SystemTime> {
    let usage = Usage { fresh: 10, out: 1, cached: 0, ..Default::default() };
    let times: Vec<SystemTime> = (0..count).map(|ix| now - Duration::from_secs(3600 * (count - ix) as u64)).collect();
    for (ix, at) in times.iter().enumerate() {
        record_in(dir, Product::Cursor, &format!("s{ix}"), Path::new("/work/site"), None, usage, 0, &mut None, *at);
    }
    times
}

#[test]
fn a_file_that_the_cap_cut_says_the_day_after_the_oldest_record_that_is_kept() {
    let dir = folder("over");
    let now = SystemTime::now();
    let times = record_hourly(&dir, MAX_RECORDS + 40, now);
    assert_eq!(load_in(&dir).records.len(), MAX_RECORDS, "the file holds the most that it keeps");
    // The 40 oldest were left out, so the oldest that is kept is the 41st written.
    let oldest_kept = times[40];
    assert_eq!(counted_from_in_dir(&dir, now), Some(day_of(oldest_kept) + 1));
    assert!(counted_from_in_dir(&dir, now) > Some(day_of(times[0])), "a day that the first records were of is not whole");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_holds_fewer_than_the_most_says_nothing_and_one_that_holds_exactly_the_most_says_it_was_cut() {
    let dir = folder("under");
    let now = SystemTime::now();
    let times = record_hourly(&dir, MAX_RECORDS - 1, now);
    assert_eq!(counted_from_in_dir(&dir, now), None, "nothing was left out of a file with room to spare");
    // One more is the most that the file keeps: nothing in it says whether another was left out.
    record_in(&dir, Product::Cursor, "one-more", Path::new("/work/site"), None, Usage { fresh: 10, ..Default::default() }, 0, &mut None, now);
    assert_eq!(load_in(&dir).records.len(), MAX_RECORDS);
    assert_eq!(counted_from_in_dir(&dir, now), Some(day_of(times[0]) + 1));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn records_that_are_older_than_the_file_keeps_are_no_part_of_the_most_and_a_file_that_is_not_there_says_nothing() {
    let dir = folder("old");
    let now = SystemTime::now();
    record_hourly(&dir, MAX_RECORDS + 5, now);
    assert!(counted_from_in_dir(&dir, now).is_some());
    // Forty days on, every record is older than the file keeps: what is left is none, and none of it is short.
    assert_eq!(counted_from_in_dir(&dir, now + Duration::from_secs(40 * 86_400)), None);
    assert_eq!(counted_from_in_dir(&dir.join("nothing-here"), now), None);
    let _ = fs::remove_dir_all(&dir);
}
