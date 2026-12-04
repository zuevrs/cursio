//! Which writers wait for the disk (b38): the file of marks does NOT, on purpose. It is written on the window's own thread, for each
//! press of a pin, an archive or a name in the Sessions card (`mark_session`) and once when an older layout's names are taken in
//! (`card_read_marks`); a full flush there (tens of milliseconds on a Mac) is a stall of the window. A change of this is a decision to
//! be made anew, and this test is where it is seen.

use super::*;
use crate::testkit::atomic_file::kit;

#[test]
fn the_marks_are_written_without_a_wait_for_the_disk_because_they_are_written_on_the_windows_thread() {
    let dir = kit::folder("marks-sync");
    let path = dir.join(FILE);
    let before = kit::synced_here();
    let (_, saved) = edit(&path, "claude:a", &Edit::Pin(true), 5);
    saved.unwrap();
    let names = BTreeMap::from([("claude:b".to_string(), "Parser".to_string())]);
    let (marks, safe) = import(&path, &names, 6);
    assert!(safe && marks.pinned("claude:a"));
    assert_eq!(kit::synced_here() - before, 0, "a press in the card waits for the disk");
    let _ = std::fs::remove_dir_all(&dir);
}
