//! What the disk said of a path belongs to the window that asked, not to the process: a window whose disk does not answer is told what it was told before, and nothing that another window was told, and
//! a window that has asked about a great many paths does not take from another the memory of a share that has stopped answering.

use super::seen::{Notes, Seen};
use crate::testkit::stuck_disk::{hold_out, until_back};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// A folder of its own with a file in it, and the place that the look of the lists asks under (`stuck_disk::place_of`).
fn a_folder_with_a_file(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let folder = crate::testkit::scratch::fresh(name);
    let file = folder.join("a.txt");
    std::fs::write(&file, "a").unwrap();
    let place = crate::stuck_disk::place_of("recent", &folder);
    (folder, file, place)
}

#[test]
fn a_window_whose_disk_does_not_answer_is_not_told_what_another_window_was_told() {
    let (_folder, file, place) = a_folder_with_a_file("seen-two-windows");
    let (first, second) = (Notes::default(), Notes::default());
    assert!(Seen::of(&first, vec![file.clone()]).exists(&file), "the first window asked, and the disk answered");
    let release = hold_out(&place);
    let began = Instant::now();
    assert!(!Seen::of(&second, vec![file.clone()]).exists(&file), "the second window has been told nothing of the path, and what the first was told is not its own");
    assert!(Seen::of(&first, vec![file.clone()]).exists(&file), "the first window has what the disk said to it before");
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_millis(500)), "neither was held by the disk that does not answer");
    release.send(()).unwrap();
    until_back(&place);
    assert!(Seen::of(&second, vec![file.clone()]).exists(&file), "the disk answers again: the second window is told now");
}

#[test]
fn a_window_that_asks_about_a_great_many_paths_keeps_to_its_own_notes() {
    let (folder, file, place) = a_folder_with_a_file("seen-many-paths");
    let (quiet, busy) = (Notes::default(), Notes::keeping(3));
    assert!(Seen::of(&quiet, vec![file.clone()]).exists(&file));
    // The other window asks about more paths than its notes hold, so that they begin again, as often as it likes.
    let many: Vec<PathBuf> = (0..8).map(|n| folder.join(format!("gone-{n}"))).collect();
    let _ = Seen::of(&busy, many);
    let release = hold_out(&place);
    assert!(Seen::of(&quiet, vec![file.clone()]).exists(&file), "the quiet window still has what the disk said to it, when the disk stops answering");
    release.send(()).unwrap();
    until_back(&place);
}
