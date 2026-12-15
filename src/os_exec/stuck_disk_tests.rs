//! Whether Windows would run a file that is opened is asked of the disk for a link (what it leads to), and that is not asked of a disk that does not answer on the thread that draws the window.

#[cfg(unix)]
use super::runs_when_opened_on_windows;
#[cfg(unix)]
use crate::testkit::stuck_disk::{hold_out, until_back};
#[cfg(unix)]
use std::time::{Duration, Instant};

#[cfg(unix)]
#[test]
fn a_path_on_a_disk_that_does_not_answer_is_taken_to_run_and_the_window_does_not_wait_for_it() {
    let folder = crate::testkit::scratch::fresh("opens-links");
    let program = folder.join("setup.exe");
    std::fs::write(&program, "x").unwrap();
    let link = folder.join("notes.txt");
    std::os::unix::fs::symlink(&program, &link).unwrap();
    let plain = folder.join("plain.txt");
    std::fs::write(&plain, "x").unwrap();
    assert!(runs_when_opened_on_windows(&link), "a link that leads to a program runs it, whatever it is called");
    assert!(!runs_when_opened_on_windows(&plain), "and a text does not");
    let place = crate::stuck_disk::place_of("opens", &folder);
    let release = hold_out(&place);
    let began = Instant::now();
    assert!(runs_when_opened_on_windows(&plain), "a path whose disk does not answer is not known to lead anywhere harmless: it is shown as text and nothing is run");
    assert!(runs_when_opened_on_windows(&plain), "and the next look is turned away at once");
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_millis(500)), "the window was held by a disk that does not answer");
    release.send(()).unwrap();
    until_back(&place);
    assert!(!runs_when_opened_on_windows(&plain), "once the disk has answered it is known to be a text");
}
