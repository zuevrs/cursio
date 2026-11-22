//! The disk is not asked about a share or a device that a line names (`\\host\share\a.txt`, `\\?\UNC\host\share\a.txt`, `\\.\pipe\a`, `\\?\GLOBALROOT\a`): to ask is to go to the network with the name of the
//! person and a hash of the password, and for a host that is down to wait for it on the thread of the window that opens the list (`os_fs::is_far`). A line is text that anything may have written, so such a
//! path is not offered, and a path of this computer is asked about as it was.

use super::*;
use std::cell::RefCell;

#[test]
fn a_share_or_a_device_that_a_line_names_is_not_asked_about_and_not_offered_and_a_local_path_is() {
    let line = r"copy \\host\share\a.txt \\?\UNC\host\share\b.txt \\.\pipe\c \\?\GLOBALROOT\d ..\x.txt";
    let runs = [Run { at: 1, folder: r"C:\work".to_string(), line: line.to_string(), exit: Some(0) }];
    let asked = RefCell::new(Vec::new());
    let exists = |path: &Path| {
        asked.borrow_mut().push(path.display().to_string());
        true
    };
    let found: Vec<String> = recent(&Sources { panes: &[], runs: &runs, home: None }, &exists).iter().map(|path| path.display().to_string()).collect();
    assert_eq!(found, [r"C:\x.txt", r"C:\work"], "what the list offers");
    assert_eq!(asked.into_inner(), [r"C:\x.txt", r"C:\work"], "what the disk was asked about: what is on this computer, and not the others");
}
