//! The scrollback that the server keeps on disk for a pane (`save_pane_in`) is not written again while the pane says what its file already says. The program of a Thread paints the same screen
//! at every beat, and a file made and moved into place for each beat of each Thread, every few seconds for as long as the server lives, is work for nobody. A change is written, the end of the
//! server writes whatever it is, and a file that has stood for a day is written once more so that `prune` does not take it for one that nobody came back to.

use super::light_tests::{feed, pane_of};
use super::*;
use crate::atomic_file::kit;

/// A beat of a program: it paints what it painted, and the pane is out of date with its file all the same (`unsaved` is what any read of the program says).
fn beat(pane: &Pane) {
    feed(pane, b"\x1b]2;a Thread\x07");
    lock(&pane.inner).unsaved = true;
}

#[test]
fn a_pane_that_prints_what_its_file_says_is_not_written_again_until_it_prints_something_else() {
    let dir = kit::folder("server-scroll-same");
    let server = Server::new_test_server();
    let (pane, _input) = pane_of(&server, 1, 1_000, 80, 24);
    feed(&pane, b"first line\r\nsecond line\r\n");
    lock(&pane.inner).unsaved = true;
    save_pane_in(&dir, &pane, 100, None, false);
    assert!(scrollsave::read(&dir, 1).is_some(), "the first time it is written");

    // The file is taken away, so that a write shows itself by being there again.
    scrollsave::remove(&dir, 1);
    for _ in 0..5 {
        beat(&pane);
        save_pane_in(&dir, &pane, 100, None, false);
    }
    assert!(scrollsave::read(&dir, 1).is_none(), "the same screen is not written again, whatever the number of beats");

    feed(&pane, b"third line\r\n");
    lock(&pane.inner).unsaved = true;
    save_pane_in(&dir, &pane, 100, None, false);
    let saved = scrollsave::read(&dir, 1).expect("a screen that changed is written");
    assert!(String::from_utf8_lossy(&saved.text).contains("third line"), "and it is the whole of what the pane has");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_end_of_the_server_writes_a_pane_whatever_its_file_says() {
    let dir = kit::folder("server-scroll-end");
    let server = Server::new_test_server();
    let (pane, _input) = pane_of(&server, 1, 1_000, 80, 24);
    feed(&pane, b"first line\r\n");
    lock(&pane.inner).unsaved = true;
    save_pane_in(&dir, &pane, 100, None, false);
    scrollsave::remove(&dir, 1);
    beat(&pane);
    save_pane_in(&dir, &pane, 100, None, false);
    assert!(scrollsave::read(&dir, 1).is_none(), "a beat leaves the file as it is");
    save_pane_in(&dir, &pane, 100, None, true);
    assert!(scrollsave::read(&dir, 1).is_some(), "the end of the server writes it");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_setting_that_was_off_and_is_on_again_writes_the_pane_once_more() {
    let dir = kit::folder("server-scroll-setting");
    let server = Server::new_test_server();
    let (pane, _input) = pane_of(&server, 1, 1_000, 80, 24);
    feed(&pane, b"first line\r\n");
    let quiet = |pane: &Pane| {
        let mut inner = lock(&pane.inner);
        inner.unsaved = true;
        inner.printed = Instant::now().checked_sub(Duration::from_secs(5)).unwrap();
    };
    let mut cleared = false;
    quiet(&pane);
    keep_scrollback_in(&server, &dir, 100, &mut cleared);
    assert!(scrollsave::read(&dir, 1).is_some(), "written once the program was quiet");

    keep_scrollback_in(&server, &dir, 0, &mut cleared);
    assert!(scrollsave::read(&dir, 1).is_none(), "off: what was kept is taken away");
    // On again, and the program paints the same screen: the file it says that it has is not there.
    quiet(&pane);
    keep_scrollback_in(&server, &dir, 100, &mut cleared);
    assert!(scrollsave::read(&dir, 1).is_some(), "what the file said went with the file");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_is_left_as_it_is_while_it_says_what_the_pane_says_and_is_not_a_day_old() {
    let at = Instant::now();
    let day = scrollsave::REWRITE_EVERY;
    assert!(file_says_it_already(Some((7, at)), 7, at), "just written");
    assert!(file_says_it_already(Some((7, at)), 7, at + day - Duration::from_secs(1)), "a moment short of a day");
    assert!(!file_says_it_already(Some((7, at)), 7, at + day), "a day old: written once more");
    assert!(!file_says_it_already(Some((7, at)), 8, at), "a pane that says something else");
    assert!(!file_says_it_already(None, 7, at), "a pane that was never written");
    assert!(day < scrollsave::MAX_AGE, "the file is written again before `prune` takes it");
}

#[test]
fn the_digest_of_a_file_is_what_it_says_and_not_when_it_was_written() {
    let first = scrollsave::Saved { cols: 80, rows: 24, saved_at: 1, lines: 2, text: b"a\r\nb".to_vec() };
    assert_eq!(first.digest(), scrollsave::Saved { saved_at: 99_999, ..first.clone() }.digest());
    let others = [
        scrollsave::Saved { cols: 81, ..first.clone() },
        scrollsave::Saved { rows: 25, ..first.clone() },
        scrollsave::Saved { lines: 3, ..first.clone() },
        scrollsave::Saved { text: b"a\r\nc".to_vec(), ..first.clone() },
    ];
    for other in others {
        assert_ne!(first.digest(), other.digest(), "{other:?}");
    }
}
