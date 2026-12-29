//! Each probe began by reading the whole temp folder for the folders that a killed probe left. A window asks for a probe for each branch that it shows, and the temp folder of a
//! machine that is never cleaned has many thousands of entries: the reading is done by the first probe of a process and then once in a minute, not at each probe.

use super::*;

#[test]
fn the_temp_folder_is_read_by_the_first_probe_of_a_process_and_then_once_in_a_minute() {
    let mut last = None;
    let begun = Instant::now();
    assert!(sweep_is_due(&mut last, begun), "the first probe of a process reads it");
    assert!(!sweep_is_due(&mut last, begun + Duration::from_secs(1)), "a probe a second later does not");
    assert!(!sweep_is_due(&mut last, begun + SWEEP_EVERY - Duration::from_millis(1)), "nor one just short of the minute");
    assert!(sweep_is_due(&mut last, begun + SWEEP_EVERY), "the one at the minute does");
    assert!(!sweep_is_due(&mut last, begun + SWEEP_EVERY + Duration::from_secs(1)), "and the minute is counted from that one");
}

/// A folder as a killed probe left it: the shape of a quarantine, the pid of no process, and nothing changed in it for two days.
#[cfg(unix)]
fn left_by_a_killed_probe(number: u32) -> PathBuf {
    let path = std::env::temp_dir().join(format!("cursio-probe-{}-{}-{number}", i32::MAX as u32, std::process::id()));
    std::fs::create_dir_all(path.join("pack")).unwrap();
    crate::os_fs::set_modified(&path, std::time::SystemTime::now() - 2 * Duration::from_secs(24 * 60 * 60)).unwrap();
    path
}

#[cfg(unix)]
#[test]
fn a_probe_that_follows_another_within_the_minute_does_not_read_the_temp_folder_again() {
    let dir = std::env::temp_dir().join(format!("cursio-sweep-gate-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // A git that is too old to do anything: a probe ends at its first question, which is also where it begins.
    let program = crate::testkit::stage::executable(&dir.join("old-git"), "#!/bin/sh\necho 'git version 2.34.1'\n");
    as_a_new_process();
    let first = left_by_a_killed_probe(1);
    probe_with(&program, &dir, "main", Duration::from_secs(30)).unwrap();
    // Left after the first probe, so that only a second one that reads the folder would take it away.
    let second = left_by_a_killed_probe(2);
    probe_with(&program, &dir, "main", Duration::from_secs(30)).unwrap();
    let (first_still, second_still) = (first.exists(), second.exists());
    let _ = std::fs::remove_dir_all(&first);
    let _ = std::fs::remove_dir_all(&second);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!first_still, "the first probe of the process reads the temp folder and clears what a killed one left");
    assert!(second_still, "the probe a moment after it does not read the folder again");
}
