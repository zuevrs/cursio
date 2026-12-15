//! The folder that a start is given (`folder_to_start_in`): a folder is told to the child, a file and nothing are not, and the disk is asked with no lock of the start held, so that a
//! folder that does not answer holds up the one start that asked and not every other start of a pane in every window.

use super::*;
use crate::testkit::scratch::Scratch;
use crate::testkit::slack_for;
use std::os::unix::ffi::OsStrExt as _;
use std::sync::mpsc;
use std::time::Duration;

#[test]
fn a_folder_is_told_to_the_child_and_a_file_or_nothing_is_not() {
    let dir = Scratch::new("pty-start-folder");
    let folder = dir.create().to_path_buf();
    let file = folder.join("a-file");
    std::fs::write(&file, b"not a folder").unwrap();
    assert_eq!(folder_to_start_in(Some(&folder)).as_deref().map(std::ffi::CStr::to_bytes), Some(folder.as_os_str().as_bytes()));
    assert!(folder_to_start_in(Some(&file)).is_none(), "a file is no folder to start in");
    assert!(folder_to_start_in(Some(&folder.join("gone"))).is_none(), "a folder that is not there is not told");
    assert!(folder_to_start_in(None).is_none());
}

#[test]
fn the_folder_is_asked_while_another_start_holds_the_lock() {
    // Another start is between its `openpty` and its `fork`, holding `SPAWN`: asking where a pane begins must not wait for it, or a folder that is slow would be waited for by the lock's holder, and by every start after.
    let dir = Scratch::new("pty-start-folder-lock");
    let folder = dir.create().to_path_buf();
    let _held = SPAWN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(folder_to_start_in(Some(&folder)).is_some());
    });
    assert_eq!(rx.recv_timeout(slack_for(Duration::from_secs(2))), Ok(true), "the folder was asked without the lock of a start");
}
