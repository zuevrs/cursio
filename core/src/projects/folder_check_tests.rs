//! The folders that the start of a window asks about (b1624) are asked together and waited for no longer than a moment in all. A folder on a
//! network share that is gone holds the one that asks for the system's own time-out, and a window that asked on the thread that draws it
//! stood still before it was on the screen. The stand-in of a share that is gone is a question that sleeps.

use super::*;
use std::fs;

/// What a dead share does to the one that asks: it does not answer, for much longer than any test or window waits.
const DEAD_FOR: Duration = Duration::from_secs(30);

/// The moment that the tests give the folders, and the time under which a start that waited the moment is told from one that waited for the dead
/// share (`WAITED_LESS_THAN`, held under `DEAD_FOR` by `slack_below`). They are seconds and not the few hundred milliseconds of the window: a thread
/// of a loaded machine was once late by half a second (`testkit::slack`).
fn moment() -> Duration {
    crate::testkit::slack_below(Duration::from_secs(2), DEAD_FOR)
}

const WAITED_LESS_THAN: Duration = Duration::from_secs(10);

fn the_stand_in() -> impl Fn(&String) -> bool + Send + Sync + 'static {
    |name| {
        if name.starts_with("dead") {
            std::thread::sleep(DEAD_FOR);
        }
        !name.starts_with("missing")
    }
}

fn names(all: &[&str]) -> Vec<String> {
    all.iter().map(|name| name.to_string()).collect()
}

#[test]
fn a_folder_that_does_not_answer_in_time_is_left_out_and_the_ones_that_did_are_kept() {
    let at = Instant::now();
    let found = asked_together(names(&["here", "dead", "missing"]), moment(), the_stand_in());
    let waited = at.elapsed();
    let bound = crate::testkit::slack_below(WAITED_LESS_THAN, DEAD_FOR);
    assert!(waited < bound, "the start waited {waited:?} for a folder that does not answer");
    assert_eq!(found.get("here"), Some(&true));
    assert_eq!(found.get("missing"), Some(&false));
    assert_eq!(found.get("dead"), None, "a folder that did not answer was taken for one that did");
}

#[test]
fn many_folders_that_do_not_answer_cost_the_start_one_wait_and_not_one_each() {
    let at = Instant::now();
    let found = asked_together(names(&["dead1", "dead2", "dead3", "dead4", "dead5", "dead6", "here"]), moment(), the_stand_in());
    let waited = at.elapsed();
    let bound = crate::testkit::slack_below(WAITED_LESS_THAN, DEAD_FOR);
    assert!(waited < bound, "six folders that do not answer cost {waited:?}");
    assert_eq!(found.len(), 1);
    assert_eq!(found.get("here"), Some(&true));
}

#[test]
fn folders_that_answer_at_once_are_all_there_and_nothing_is_asked_of_no_folder() {
    let found = asked_together(names(&["a", "missing-b", "c"]), Duration::from_secs(5), the_stand_in());
    let wanted: HashMap<String, bool> = [("a".to_string(), true), ("missing-b".to_string(), false), ("c".to_string(), true)].into();
    assert_eq!(found, wanted);
    assert!(asked_together(Vec::<String>::new(), Duration::from_secs(5), the_stand_in()).is_empty());
}

#[test]
fn the_folders_of_the_disk_are_told_as_they_are() {
    let dir = std::env::temp_dir().join(format!("cursio-folder-check-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("inside")).unwrap();
    fs::write(dir.join("file.txt"), "not a folder").unwrap();
    let asked = [dir.join("inside"), dir.join("file.txt"), dir.join("nowhere")];
    let found = dirs_within(&asked, Duration::from_secs(30));
    assert_eq!(found.get(&asked[0]), Some(&true));
    assert_eq!(found.get(&asked[1]), Some(&false), "a file is no folder");
    assert_eq!(found.get(&asked[2]), Some(&false));
    let _ = fs::remove_dir_all(&dir);
}
