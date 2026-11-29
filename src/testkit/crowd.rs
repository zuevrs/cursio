//! A folder of very many files, made within a time, for the tests of a reader that is judged by a folder of 100,000 files (`sessions::hostile_more_tests`).
//!
//! Each file is three calls to the file system (create, set the time, close): 8 s for 100,000 of them on a quiet Mac, and 8 s more to take the folder away. What the test judges is the
//! scan of the folder, and the making and the taking away are the file system's, which is as slow as the machine is busy: the night audit of 2026-11-19 ended
//! `codex_in_a_folder_of_100000_files` and `omp_in_a_folder_of_100000_files` at 300 s, with nothing said of where the time went (b2928, b2929). So the making is kept to a time that
//! the test gives it, and it says how many files it made in it. A test that gets all of them judges the crowd that it was written for; one that does not judges the crowd that there
//! was time for, says how large it was, and costs the time twice (the making, and the taking away of what was made) and a scan, and not whatever the machine makes of it.
//!
//! Making them on several threads was tried and is no help in one folder, which answers one create at a time: 2,003 files took 1.8 s by one thread and 3.3 s by eight, on a Windows computer.

use std::fs::File;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

/// What `make` made.
#[derive(Debug)]
pub struct Crowd {
    /// How many files, of the count that was asked for.
    pub files: usize,
    /// How long the making took. The tests of this file read it on every system, and the crowd of 100,000 files (which only a Unix is given) says it in the line of its cell.
    pub took: Duration,
}

/// Makes up to `count` empty files in `folder` (which is there), the `n`-th named `name(n)` (the names are to differ), each last written at `written`, and stops when `within` has gone
/// by: the time is read before each file. It says how many it made. The error is a file that could not be made, named, and how far the making had got.
pub fn make(folder: &Path, count: usize, written: SystemTime, within: Duration, name: impl Fn(usize) -> String) -> Result<Crowd, String> {
    let began = Instant::now();
    for n in 0..count {
        if began.elapsed() >= within {
            return Ok(Crowd { files: n, took: began.elapsed() });
        }
        let path = folder.join(name(n));
        let file = File::create(&path).map_err(|error| format!("the file {n} of {count} ({}): {error}", path.display()))?;
        file.set_modified(written).map_err(|error| format!("the file {n} of {count} ({}): {error}", path.display()))?;
    }
    Ok(Crowd { files: count, took: began.elapsed() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;
    use crate::testkit::slack_for;
    use std::collections::BTreeSet;

    fn names_in(folder: &Path) -> BTreeSet<String> {
        std::fs::read_dir(folder).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()
    }

    fn apart_in_millis(a: SystemTime, b: SystemTime) -> u128 {
        a.duration_since(b).unwrap_or_else(|early| early.duration()).as_millis()
    }

    #[test]
    fn a_crowd_that_is_made_in_its_time_has_each_name_once_and_each_file_dated_as_asked() {
        let scratch = Scratch::new("crowd-made");
        let folder = scratch.create().to_path_buf();
        let written = SystemTime::now() - Duration::from_secs(100 * 3600);
        let name = |n: usize| format!("junk-{n}.jsonl");
        let crowd = make(&folder, 1_003, written, slack_for(Duration::from_secs(120)), name).unwrap();
        assert_eq!(crowd.files, 1_003, "all of them, in a time that a quiet machine needs a tenth of");
        assert!(crowd.took > Duration::ZERO, "and it says how long the making took");
        assert_eq!(names_in(&folder), (0..1_003).map(name).collect::<BTreeSet<_>>(), "every name, once");
        for n in [0, 1, 500, 1_002] {
            let at = std::fs::metadata(folder.join(name(n))).unwrap().modified().unwrap();
            assert!(apart_in_millis(at, written) < 2, "the file {n} was last written when it was asked to be");
        }
    }

    #[test]
    fn a_crowd_that_is_not_made_in_its_time_says_how_many_files_there_are_and_has_exactly_those() {
        let scratch = Scratch::new("crowd-late");
        let folder = scratch.create().to_path_buf();
        let none = make(&folder, 5_000, SystemTime::now(), Duration::ZERO, |n| format!("junk-{n}")).unwrap();
        assert_eq!(none.files, 0, "the time was over before the first file");
        assert_eq!(names_in(&folder).len(), 0);
        // Each name takes 50 ms to give, so that a crowd of 100,000 cannot be made in the time that is given, whatever the machine is.
        let slow = |n: usize| {
            std::thread::sleep(Duration::from_millis(50));
            format!("junk-{n}")
        };
        let some = make(&folder, 100_000, SystemTime::now(), Duration::from_secs(1), slow).unwrap();
        assert!(some.files < 100_000, "{some:?}");
        assert!(some.took >= Duration::from_secs(1), "the making stops when its time is over, and says how long it took: {some:?}");
        assert_eq!(names_in(&folder).len(), some.files, "the files that are there are the ones that it says");
    }

    #[test]
    fn a_file_that_cannot_be_made_is_told_by_its_name_and_by_how_far_the_making_had_got() {
        let scratch = Scratch::new("crowd-refused");
        let folder = scratch.create().to_path_buf();
        let said = make(&folder.join("not-there"), 10, SystemTime::now(), slack_for(Duration::from_secs(60)), |n| format!("junk-{n}")).unwrap_err();
        assert!(said.contains("the file 0 of 10") && said.contains("junk-0"), "{said}");
    }
}
