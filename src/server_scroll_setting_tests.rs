//! The setting `scrollback_saved` as the standalone server's saving thread lives it (b115). Every second the thread asks
//! `keep_scrollback_in` what to do about the scrollback that is kept: with the setting off, what was kept is taken away (once, until the
//! setting has been on again) and nothing is written; with it on, a pane whose program has been quiet is kept and nothing is taken away.
//! The thread reads the setting from the config and the folder from `config::data_dir`, which are of the whole process, so a test
//! gives the function what the thread would have read: a folder of its own, and the number that the setting makes. The panes are the
//! server's test panes (no program, no terminal).

use super::light_tests::{feed, numbers, pane_of};
use super::*;
use crate::atomic_file::kit;
use std::path::Path;

/// The number that `scrollback_saved` makes in a config file: what the thread reads every ten seconds.
fn setting(text: &str) -> usize {
    config::Config::parse(text).expect("a config file that reads").terminal.scrollback_saved
}

/// A pane of `server` that printed something that is not on the disk, `ago` before now.
fn printed_ago(server: &Server, id: u32, ago: Duration) -> (Arc<Pane>, mpsc::Receiver<Vec<u8>>) {
    let (pane, inputs) = pane_of(server, id, 1_000, 80, 24);
    feed(&pane, &numbers(300));
    {
        let mut inner = lock(&pane.inner);
        inner.unsaved = true;
        inner.printed = Instant::now().checked_sub(ago).expect("a machine that has been up for more than a moment");
    }
    (pane, inputs)
}

/// What an earlier server kept of a pane that this one does not have: the folder outlives a server.
fn kept_before(dir: &Path, pane: u32) {
    let saved = scrollsave::Saved { cols: 80, rows: 24, saved_at: scrollsave::now(), lines: 2, text: b"what\r\nwas there".to_vec() };
    scrollsave::write(dir, pane, &saved).expect("a file of an earlier server");
}

#[test]
fn a_server_whose_setting_is_switched_off_takes_away_what_it_kept_and_writes_nothing_while_it_is_off() {
    let dir = kit::folder("scroll-setting-off");
    let server = Server::new_test_server();
    let (pane, _inputs) = printed_ago(&server, 1, QUIET_BEFORE_SAVING + Duration::from_secs(1));
    let (on, off) = (setting("[terminal]\nscrollback_saved = 5000\n"), setting("[terminal]\nscrollback_saved = 0\n"));
    assert!(on > 0 && off == 0, "the numbers that the setting makes: {on} and {off}");
    kept_before(&dir, 9);
    let mut cleared = false;

    // On: the pane that has been quiet is kept, beside what an earlier server kept.
    keep_scrollback_in(&server, &dir, on, &mut cleared);
    assert!(scrollsave::read(&dir, 1).is_some() && scrollsave::read(&dir, 9).is_some());

    // Switched off: all of it is taken away, whichever server kept it.
    keep_scrollback_in(&server, &dir, off, &mut cleared);
    assert!(!scrollsave::path(&dir, 1).exists() && !scrollsave::path(&dir, 9).exists(), "what was kept is taken away");

    // Nothing is written while it is off, whatever the pane has not saved and however long it has been quiet.
    lock(&pane.inner).unsaved = true;
    keep_scrollback_in(&server, &dir, off, &mut cleared);
    assert!(!scrollsave::path(&dir, 1).exists(), "nothing is kept while the setting is off");

    // Switched on and off again: kept, and taken away again.
    keep_scrollback_in(&server, &dir, on, &mut cleared);
    assert!(scrollsave::read(&dir, 1).is_some());
    keep_scrollback_in(&server, &dir, off, &mut cleared);
    assert!(!scrollsave::path(&dir, 1).exists(), "it is taken away each time that the setting is switched off");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_server_whose_setting_is_on_keeps_the_pane_that_has_been_quiet_and_takes_nothing_away() {
    let dir = kit::folder("scroll-setting-on");
    let server = Server::new_test_server();
    let (_quiet, _a) = printed_ago(&server, 1, QUIET_BEFORE_SAVING + Duration::from_secs(1));
    let (busy, _b) = printed_ago(&server, 2, Duration::ZERO);
    // A pane that is still printing: the look writes the quiet pane first, and that takes as long as the disk takes (seconds, on a machine that scans what is written), so
    // a pane that printed at the start of the test is no longer a pane that printed a moment ago when the look comes to it.
    lock(&busy.inner).printed = Instant::now() + Duration::from_secs(3600);
    kept_before(&dir, 9);
    let on = setting("[terminal]\nscrollback_saved = 5000\n");
    let mut cleared = false;

    // Two looks, a second apart.
    keep_scrollback_in(&server, &dir, on, &mut cleared);
    keep_scrollback_in(&server, &dir, on, &mut cleared);
    assert!(scrollsave::read(&dir, 1).is_some(), "the pane that has been quiet is kept");
    assert!(scrollsave::read(&dir, 9).is_some(), "what an earlier server kept is not taken away while the setting is on");
    assert!(!scrollsave::path(&dir, 2).exists(), "a pane that printed a moment ago is left for a quieter moment");
    assert!(!cleared, "nothing was taken away");
    let _ = std::fs::remove_dir_all(&dir);
}
