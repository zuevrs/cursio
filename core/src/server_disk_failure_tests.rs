//! The scrollback that the server keeps on disk for each pane (`save_pane_in`, which the saving thread asks of every pane each second)
//! against a folder that refuses the write. The ask: nothing panics and the pane goes on, a pane that printed nothing since is NOT written
//! again by the next second's tick (a disk that stays full would otherwise be hit once a second for each pane, and each time the whole
//! history would be cut out of the terminal first), and the next thing the program prints is saved whole, which clears the failure.

#[cfg(unix)]
use super::light_tests::{feed, pane_of};
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::atomic_file::kit;

#[cfg(unix)]
#[test]
fn a_scrollback_that_could_not_be_written_waits_for_the_next_thing_the_program_prints_and_the_pane_goes_on() {
    if kit::is_root() {
        return;
    }
    let dir = kit::folder("server-scroll-refused");
    let server = Server::new_test_server();
    let (pane, _input) = pane_of(&server, 1, 1_000, 80, 24);
    feed(&pane, b"first line\r\nsecond line\r\n");
    lock(&pane.inner).unsaved = true;

    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    // The best of several: a loaded machine slows one try, and what is asked is what a refused save itself costs.
    let best = (0..5)
        .map(|_| {
            lock(&pane.inner).unsaved = true;
            let began = Instant::now();
            save_pane_in(&dir, &pane, 100, None, false);
            began.elapsed()
        })
        .min()
        .unwrap();
    assert!(best < Duration::from_millis(50), "a refused write does not hold the saving thread: {best:?}");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(scrollsave::read(&dir, 1).is_none(), "nothing was written");

    // The pane goes on: what its program prints is heard, and the lock of the pane was let go of before the write.
    feed(&pane, b"third line\r\n");
    assert!(!lock(&pane.inner).unsaved, "the failure did not ask for itself again: a thousand ticks of the saving thread are no writes");
    lock(&pane.inner).printed = Instant::now().checked_sub(Duration::from_secs(5)).unwrap();
    for _ in 0..1_000 {
        save_pane_in(&dir, &pane, 100, Some(QUIET_BEFORE_SAVING), false);
    }
    assert!(scrollsave::read(&dir, 1).is_none(), "a pane that printed nothing new is not written, whatever the last write came to");

    // The next thing that the program prints is a real change: the whole history is written, and the failure is behind.
    lock(&pane.inner).unsaved = true;
    save_pane_in(&dir, &pane, 100, None, false);
    let saved = scrollsave::read(&dir, 1).expect("the scrollback is on disk once the folder takes it");
    let text = String::from_utf8_lossy(&saved.text).into_owned();
    for line in ["first line", "second line", "third line"] {
        assert!(text.contains(line), "{line:?} is in what was written: {text:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
